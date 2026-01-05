//! IntentPlanner - LLM 输出结构化 Plan
//!
//! 负责将用户自然语言输入转换为结构化的 Plan

use super::types::*;
use crate::error::{AppError, AppResult};
use crate::llm::cloud::bailian::{BailianClient, Message, get_api_key_from_env};
use std::collections::HashMap;

/// Intent Planner 配置
#[derive(Debug, Clone)]
pub struct PlannerConfig {
    /// 使用的模型
    pub model: String,
    /// 温度
    pub temperature: f32,
    /// 最大 token
    pub max_tokens: Option<i32>,
    /// 是否启用回退（当 LLM 不可用时）
    pub enable_fallback: bool,
}

impl Default for PlannerConfig {
    fn default() -> Self {
        Self {
            model: "qwen-plus".to_string(),
            temperature: 0.3,
            max_tokens: Some(800i32),
            enable_fallback: true,
        }
    }
}

/// Intent Planner
pub struct IntentPlanner {
    config: PlannerConfig,
}

impl IntentPlanner {
    pub fn new() -> Self {
        Self {
            config: PlannerConfig::default(),
        }
    }

    pub fn with_config(config: PlannerConfig) -> Self {
        Self { config }
    }

    /// 将用户输入转换为 Plan
    pub async fn plan(&self, input: &str, context: Option<&PlannerContext>) -> AppResult<Plan> {
        // 尝试 LLM 规划
        if let Some(api_key) = get_api_key_from_env() {
            match self.plan_with_llm(input, context, &api_key).await {
                Ok(plan) => return Ok(plan),
                Err(e) => {
                    tracing::warn!("LLM planning failed, falling back to rules: {}", e);
                    if !self.config.enable_fallback {
                        return Err(e);
                    }
                }
            }
        }

        // 回退到规则匹配
        self.plan_with_rules(input)
    }

    /// 使用 LLM 生成 Plan
    async fn plan_with_llm(
        &self,
        input: &str,
        context: Option<&PlannerContext>,
        api_key: &str,
    ) -> AppResult<Plan> {
        let client = BailianClient::new(api_key);

        let prompt = self.build_prompt(input, context);
        let messages = vec![Message {
            role: "user".to_string(),
            content: prompt,
        }];

        let (response, _usage) = client
            .chat(
                &self.config.model,
                messages,
                self.config.temperature,
                self.config.max_tokens,
            )
            .await?;

        // 解析 LLM 响应
        self.parse_llm_response(&response)
    }

    /// 构建 LLM Prompt
    fn build_prompt(&self, input: &str, context: Option<&PlannerContext>) -> String {
        let context_str = if let Some(ctx) = context {
            format!(
                "\n## 上下文\n- 最近消息: {:?}\n- 当前资源: {:?}\n",
                ctx.recent_messages, ctx.current_resource
            )
        } else {
            String::new()
        };

        format!(
            r#"你是一个意图规划助手。根据用户输入，输出一个结构化的执行计划（JSON）。

## 输出格式
{{
  "intent_kind": "READ" 或 "WRITE",
  "read_operation": "LIST" | "GET" | "SEARCH" | "AGGREGATE" (仅当 intent_kind=READ),
  "write_operation": "CREATE" | "UPDATE" | "DELETE" | "COMPLETE" (仅当 intent_kind=WRITE),
  "target": {{
    "resource_type": "task" | "entry" | "calendar_event" | "setting",
    "resource_id": "可选，用于 GET/UPDATE/DELETE/COMPLETE",
    "filters": {{
      "keyword": "搜索关键词",
      "status": "状态过滤",
      "page": 1,
      "page_size": 20
    }}
  }},
  "args": {{
    "title": "任务标题（创建/更新时）",
    "content": "内容",
    "due_date": "截止日期"
  }},
  "requires_confirmation": false,
  "reasoning": "选择理由",
  "confidence": 0.95
}}

## 规则
1. 查询类意图（有什么/查看/列出/找/搜索）→ intent_kind = "READ"
2. 创建类意图（创建/新建/添加/记录）→ intent_kind = "WRITE", write_operation = "CREATE"
3. 更新类意图（修改/更新/改）→ intent_kind = "WRITE", write_operation = "UPDATE"
4. 删除类意图（删除/移除）→ intent_kind = "WRITE", write_operation = "DELETE", requires_confirmation = true
5. 完成类意图（完成/标记完成）→ intent_kind = "WRITE", write_operation = "COMPLETE"
{context_str}
## 用户输入
"{input}"

请只输出 JSON，不要有其他内容。
"#
        )
    }

    /// 解析 LLM 响应
    fn parse_llm_response(&self, response: &str) -> AppResult<Plan> {
        // 提取 JSON
        let json_str = extract_json(response);

        // 解析为 Plan
        let plan: Plan = serde_json::from_str(&json_str)
            .map_err(|e| AppError::Internal(format!("Failed to parse Plan: {} - Response: {}", e, json_str)))?;

        // 验证 Plan
        plan.validate()
            .map_err(|e| AppError::InvalidInput(e.to_string()))?;

        Ok(plan)
    }

    /// 使用规则生成 Plan（回退方案）
    fn plan_with_rules(&self, input: &str) -> AppResult<Plan> {
        let input_lower = input.to_lowercase();

        // 查询信号
        let query_signals = [
            "有什么", "有哪些", "有多少", "有几个", "查看", "列出", "显示",
            "看看", "找找", "什么", "哪些", "哪个", "搜索", "查询",
        ];

        // 创建信号
        let create_signals = ["创建", "新建", "添加", "记录", "新增"];

        // 删除信号
        let delete_signals = ["删除", "移除", "去掉"];

        // 完成信号
        let complete_signals = ["完成", "标记完成", "做完了"];

        // 资源类型检测
        let resource_type = if input_lower.contains("任务") || input_lower.contains("待办") {
            ResourceType::Task
        } else if input_lower.contains("日程") || input_lower.contains("日历") {
            ResourceType::CalendarEvent
        } else if input_lower.contains("设置") {
            ResourceType::Setting
        } else {
            ResourceType::Entry
        };

        // 判断意图类别
        let is_query = query_signals.iter().any(|s| input_lower.contains(s));
        let is_create = create_signals.iter().any(|s| input_lower.contains(s));
        let is_delete = delete_signals.iter().any(|s| input_lower.contains(s));
        let is_complete = complete_signals.iter().any(|s| input_lower.contains(s));

        // 优先级：查询 > 删除 > 完成 > 创建
        if is_query && !is_create && !is_delete && !is_complete {
            // 查询意图
            let operation = if input_lower.contains("搜索") || input_lower.contains("找") {
                ReadOperation::Search
            } else {
                ReadOperation::List
            };

            // 提取搜索关键词
            let keyword = extract_keyword(&input_lower);

            Ok(Plan {
                intent_kind: IntentKind::Read,
                read_operation: Some(operation),
                write_operation: None,
                target: Target {
                    resource_type,
                    resource_id: None,
                    filters: Some(TargetFilters {
                        keyword,
                        status: None,
                        time_start: None,
                        time_end: None,
                        page: Some(1),
                        page_size: Some(20),
                    }),
                },
                args: HashMap::new(),
                requires_confirmation: false,
                reasoning: Some("规则匹配：查询意图".to_string()),
                confidence: 0.7,
            })
        } else if is_delete {
            // 删除意图
            Ok(Plan {
                intent_kind: IntentKind::Write,
                read_operation: None,
                write_operation: Some(WriteOperation::Delete),
                target: Target {
                    resource_type,
                    resource_id: None, // 需要澄清
                    filters: None,
                },
                args: HashMap::new(),
                requires_confirmation: true,
                reasoning: Some("规则匹配：删除意图".to_string()),
                confidence: 0.6,
            })
        } else if is_complete {
            // 完成意图
            Ok(Plan {
                intent_kind: IntentKind::Write,
                read_operation: None,
                write_operation: Some(WriteOperation::Complete),
                target: Target {
                    resource_type,
                    resource_id: None, // 需要澄清
                    filters: None,
                },
                args: HashMap::new(),
                requires_confirmation: false,
                reasoning: Some("规则匹配：完成意图".to_string()),
                confidence: 0.6,
            })
        } else if is_create {
            // 创建意图
            let content = extract_content(input);

            let mut args = HashMap::new();
            if let Some(c) = content {
                match resource_type {
                    ResourceType::Task => {
                        args.insert("title".to_string(), serde_json::Value::String(c));
                    }
                    _ => {
                        args.insert("content".to_string(), serde_json::Value::String(c));
                    }
                }
            }

            Ok(Plan {
                intent_kind: IntentKind::Write,
                read_operation: None,
                write_operation: Some(WriteOperation::Create),
                target: Target {
                    resource_type,
                    resource_id: None,
                    filters: None,
                },
                args,
                requires_confirmation: false,
                reasoning: Some("规则匹配：创建意图".to_string()),
                confidence: 0.7,
            })
        } else {
            // 默认为查询
            Ok(Plan {
                intent_kind: IntentKind::Read,
                read_operation: Some(ReadOperation::List),
                write_operation: None,
                target: Target {
                    resource_type: ResourceType::Entry,
                    resource_id: None,
                    filters: Some(TargetFilters::default()),
                },
                args: HashMap::new(),
                requires_confirmation: false,
                reasoning: Some("默认：查询意图".to_string()),
                confidence: 0.5,
            })
        }
    }
}

impl Default for IntentPlanner {
    fn default() -> Self {
        Self::new()
    }
}

/// Planner 上下文
#[derive(Debug, Clone)]
pub struct PlannerContext {
    /// 最近消息
    pub recent_messages: Vec<String>,
    /// 当前资源（如果在某个上下文中）
    pub current_resource: Option<CurrentResource>,
}

/// 当前资源
#[derive(Debug, Clone)]
pub struct CurrentResource {
    pub resource_type: ResourceType,
    pub resource_id: String,
}

/// 从响应中提取 JSON
fn extract_json(response: &str) -> String {
    // 尝试找到 JSON 对象的开始和结束
    if let Some(start) = response.find('{') {
        if let Some(end) = response.rfind('}') {
            if end > start {
                return response[start..=end].to_string();
            }
        }
    }
    response.to_string()
}

/// 提取关键词
fn extract_keyword(input: &str) -> Option<String> {
    // 简单的关键词提取：搜索/找 之后的内容
    let keywords = ["搜索", "找", "关于"];
    for kw in keywords {
        if let Some(pos) = input.find(kw) {
            let after = &input[pos + kw.len()..];
            let trimmed = after.trim();
            if !trimmed.is_empty() {
                // 取第一个有意义的词
                let word: String = trimmed.chars().take_while(|c| !c.is_whitespace()).collect();
                if !word.is_empty() {
                    return Some(word);
                }
            }
        }
    }
    None
}

/// 提取内容（创建时）
fn extract_content(input: &str) -> Option<String> {
    // 尝试提取冒号后的内容
    if let Some(pos) = input.find(['：', ':']) {
        let content = input[pos + 1..].trim();
        if !content.is_empty() {
            return Some(content.to_string());
        }
    }

    // 尝试提取关键词后的内容
    let create_keywords = ["创建", "新建", "添加", "记录", "任务", "记录"];
    for kw in create_keywords {
        if let Some(pos) = input.find(kw) {
            let after = &input[pos + kw.len()..];
            let trimmed = after.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_plan_with_rules_query() {
        let planner = IntentPlanner::new();
        let plan = planner.plan_with_rules("我有什么任务").unwrap();

        assert_eq!(plan.intent_kind, IntentKind::Read);
        assert_eq!(plan.read_operation, Some(ReadOperation::List));
        assert_eq!(plan.target.resource_type, ResourceType::Task);
    }

    #[tokio::test]
    async fn test_plan_with_rules_create() {
        let planner = IntentPlanner::new();
        let plan = planner.plan_with_rules("创建任务：完成报告").unwrap();

        assert_eq!(plan.intent_kind, IntentKind::Write);
        assert_eq!(plan.write_operation, Some(WriteOperation::Create));
        assert!(plan.args.contains_key("title"));
    }

    #[tokio::test]
    async fn test_plan_with_rules_search() {
        let planner = IntentPlanner::new();
        let plan = planner.plan_with_rules("搜索会议记录").unwrap();

        assert_eq!(plan.intent_kind, IntentKind::Read);
        assert_eq!(plan.read_operation, Some(ReadOperation::Search));
    }
}

//! Agent 计划生成器
//!
//! 根据用户意图生成可执行的多步骤计划
//! 根据任务复杂度自动选择合适的模型级别

use serde::{Deserialize, Serialize};
use crate::error::{AppError, AppResult};
use crate::llm::cloud::bailian::{BailianClient, Message, get_api_key_from_env};
use crate::llm::router::{ModelRouter, ComplexityAssessment};
use crate::config::ModelTierConfig;

/// 执行计划
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentPlan {
    /// 计划 ID
    pub id: String,
    /// 用户原始意图
    pub intent: String,
    /// 执行步骤
    pub steps: Vec<PlanStep>,
    /// 计划状态
    pub status: PlanStatus,
    /// 创建时间
    pub created_at: i64,
}

/// 计划状态
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlanStatus {
    /// 等待执行
    Pending,
    /// 执行中
    Running,
    /// 已完成
    Completed,
    /// 失败
    Failed,
    /// 已取消
    Cancelled,
}

/// 计划步骤
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlanStep {
    /// 步骤 ID
    pub id: String,
    /// 步骤序号
    pub order: u32,
    /// 步骤描述
    pub description: String,
    /// 使用的工具
    pub tool: String,
    /// 工具参数
    pub parameters: serde_json::Value,
    /// 依赖的步骤 ID
    pub depends_on: Vec<String>,
    /// 步骤状态
    pub status: StepStatus,
    /// 执行结果
    pub result: Option<serde_json::Value>,
    /// 错误信息
    pub error: Option<String>,
}

/// 步骤状态
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StepStatus {
    /// 等待
    Pending,
    /// 执行中
    Running,
    /// 成功
    Success,
    /// 失败
    Failed,
    /// 跳过
    Skipped,
}

/// 可用的工具定义
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolDefinition {
    pub name: String,
    pub description: String,
    pub parameters: serde_json::Value,
}

/// 计划生成器
pub struct Planner {
    available_tools: Vec<ToolDefinition>,
    model_router: ModelRouter,
}

impl Planner {
    /// 创建计划生成器
    pub fn new() -> Self {
        Self {
            available_tools: Self::default_tools(),
            model_router: ModelRouter::default(),
        }
    }
    
    /// 创建计划生成器，使用自定义模型配置
    pub fn with_config(config: ModelTierConfig) -> Self {
        Self {
            available_tools: Self::default_tools(),
            model_router: ModelRouter::new(config),
        }
    }
    
    /// 评估任务复杂度
    pub fn assess_complexity(&self, intent: &str, estimated_steps: usize) -> ComplexityAssessment {
        self.model_router.assess_agent_complexity(intent, estimated_steps)
    }
    
    /// 获取推荐的模型
    pub fn get_recommended_model(&self, intent: &str, estimated_steps: usize) -> (&str, ComplexityAssessment) {
        let assessment = self.assess_complexity(intent, estimated_steps);
        let model = self.model_router.get_model_for_tier(assessment.recommended_tier);
        (model, assessment)
    }

    /// 默认可用工具
    fn default_tools() -> Vec<ToolDefinition> {
        vec![
            ToolDefinition {
                name: "create_entry".to_string(),
                description: "创建新的记录条目".to_string(),
                parameters: serde_json::json!({
                    "type": "object",
                    "properties": {
                        "content": { "type": "string", "description": "条目内容" },
                        "entry_type": { "type": "string", "enum": ["task", "diary", "idea", "knowledge"] }
                    }
                }),
            },
            ToolDefinition {
                name: "search_entries".to_string(),
                description: "搜索记录条目".to_string(),
                parameters: serde_json::json!({
                    "type": "object",
                    "properties": {
                        "query": { "type": "string", "description": "搜索关键词" },
                        "entry_type": { "type": "string", "description": "条目类型过滤" }
                    }
                }),
            },
            ToolDefinition {
                name: "update_entry".to_string(),
                description: "更新记录条目".to_string(),
                parameters: serde_json::json!({
                    "type": "object",
                    "properties": {
                        "id": { "type": "string", "description": "条目 ID" },
                        "content": { "type": "string", "description": "新内容" },
                        "status": { "type": "string", "enum": ["active", "completed", "archived"] }
                    }
                }),
            },
            ToolDefinition {
                name: "send_notification".to_string(),
                description: "发送通知提醒".to_string(),
                parameters: serde_json::json!({
                    "type": "object",
                    "properties": {
                        "title": { "type": "string", "description": "通知标题" },
                        "body": { "type": "string", "description": "通知内容" }
                    }
                }),
            },
            ToolDefinition {
                name: "schedule_reminder".to_string(),
                description: "设置定时提醒".to_string(),
                parameters: serde_json::json!({
                    "type": "object",
                    "properties": {
                        "message": { "type": "string", "description": "提醒内容" },
                        "time": { "type": "string", "description": "提醒时间 (ISO8601)" }
                    }
                }),
            },
            ToolDefinition {
                name: "generate_summary".to_string(),
                description: "生成内容摘要".to_string(),
                parameters: serde_json::json!({
                    "type": "object",
                    "properties": {
                        "entry_ids": { "type": "array", "items": { "type": "string" }, "description": "条目ID列表" },
                        "summary_type": { "type": "string", "enum": ["daily", "weekly", "custom"] }
                    }
                }),
            },
        ]
    }

    /// 添加自定义工具
    pub fn add_tool(&mut self, tool: ToolDefinition) {
        self.available_tools.push(tool);
    }

    /// 根据用户意图生成执行计划
    pub async fn generate(&self, intent: &str) -> AppResult<AgentPlan> {
        // 先尝试使用规则匹配简单意图
        if let Some(plan) = self.try_rule_based(intent) {
            return Ok(plan);
        }

        // 复杂意图使用 LLM 生成
        self.generate_with_llm(intent).await
    }

    /// 规则匹配简单意图
    fn try_rule_based(&self, intent: &str) -> Option<AgentPlan> {
        let intent_lower = intent.to_lowercase();
        let now = chrono::Utc::now().timestamp();
        let plan_id = uuid::Uuid::new_v4().to_string();

        // 创建任务
        if intent_lower.contains("创建任务") || intent_lower.contains("添加任务") {
            let content = intent.replace("创建任务", "").replace("添加任务", "").trim().to_string();
            return Some(AgentPlan {
                id: plan_id.clone(),
                intent: intent.to_string(),
                status: PlanStatus::Pending,
                created_at: now,
                steps: vec![PlanStep {
                    id: format!("{}-1", plan_id),
                    order: 1,
                    description: "创建新任务".to_string(),
                    tool: "create_entry".to_string(),
                    parameters: serde_json::json!({
                        "content": content,
                        "entry_type": "task"
                    }),
                    depends_on: vec![],
                    status: StepStatus::Pending,
                    result: None,
                    error: None,
                }],
            });
        }

        // 搜索
        if intent_lower.contains("搜索") || intent_lower.contains("查找") {
            let query = intent
                .replace("搜索", "")
                .replace("查找", "")
                .trim()
                .to_string();
            return Some(AgentPlan {
                id: plan_id.clone(),
                intent: intent.to_string(),
                status: PlanStatus::Pending,
                created_at: now,
                steps: vec![PlanStep {
                    id: format!("{}-1", plan_id),
                    order: 1,
                    description: format!("搜索: {}", query),
                    tool: "search_entries".to_string(),
                    parameters: serde_json::json!({ "query": query }),
                    depends_on: vec![],
                    status: StepStatus::Pending,
                    result: None,
                    error: None,
                }],
            });
        }

        // 提醒
        if intent_lower.contains("提醒") {
            return Some(AgentPlan {
                id: plan_id.clone(),
                intent: intent.to_string(),
                status: PlanStatus::Pending,
                created_at: now,
                steps: vec![PlanStep {
                    id: format!("{}-1", plan_id),
                    order: 1,
                    description: "设置提醒".to_string(),
                    tool: "schedule_reminder".to_string(),
                    parameters: serde_json::json!({
                        "message": intent,
                        "time": chrono::Utc::now().checked_add_signed(chrono::Duration::hours(1))
                            .map(|t| t.to_rfc3339())
                            .unwrap_or_default()
                    }),
                    depends_on: vec![],
                    status: StepStatus::Pending,
                    result: None,
                    error: None,
                }],
            });
        }

        None
    }

    /// 使用 LLM 生成计划
    async fn generate_with_llm(&self, intent: &str) -> AppResult<AgentPlan> {
        let api_key = get_api_key_from_env()
            .ok_or_else(|| AppError::Internal("未设置 BAILIAN_API_KEY".to_string()))?;

        let client = BailianClient::new(&api_key);

        // 构建工具描述
        let tools_desc: Vec<String> = self.available_tools.iter()
            .map(|t| format!("- {}: {}", t.name, t.description))
            .collect();

        let prompt = format!(
            r#"你是一个任务规划助手。根据用户意图生成执行计划。

可用工具：
{}

用户意图：{}

请生成执行计划，返回 JSON 格式：
{{
  "steps": [
    {{
      "order": 1,
      "description": "步骤描述",
      "tool": "工具名称",
      "parameters": {{}},
      "depends_on": []
    }}
  ]
}}

注意：
1. 步骤应该尽量简单明确
2. 如果有依赖关系，填写 depends_on
3. parameters 必须符合工具的参数定义

JSON 结果："#,
            tools_desc.join("\n"),
            intent
        );

        let messages = vec![Message {
            role: "user".to_string(),
            content: prompt,
        }];

        // 先用初级模型估算步骤数，然后根据复杂度选择模型
        // 对于计划生成，先使用中级模型，如果任务复杂再升级
        let (model, assessment) = self.get_recommended_model(intent, 3); // 假设平均3步
        tracing::info!(
            "Agent planning using model: {} (tier: {:?}, score: {}, reason: {})",
            model, assessment.recommended_tier, assessment.score, assessment.reason
        );

        let (response, _) = client.chat(model, messages, 0.3, Some(1000)).await?;

        // 解析 LLM 响应
        #[derive(Deserialize)]
        struct LLMPlanResponse {
            steps: Vec<LLMStep>,
        }

        #[derive(Deserialize)]
        struct LLMStep {
            order: u32,
            description: String,
            tool: String,
            parameters: serde_json::Value,
            #[serde(default)]
            depends_on: Vec<String>,
        }

        let now = chrono::Utc::now().timestamp();
        let plan_id = uuid::Uuid::new_v4().to_string();

        match serde_json::from_str::<LLMPlanResponse>(&response.trim()) {
            Ok(llm_plan) => {
                let steps = llm_plan.steps.into_iter().map(|s| PlanStep {
                    id: format!("{}-{}", plan_id, s.order),
                    order: s.order,
                    description: s.description,
                    tool: s.tool,
                    parameters: s.parameters,
                    depends_on: s.depends_on,
                    status: StepStatus::Pending,
                    result: None,
                    error: None,
                }).collect();

                Ok(AgentPlan {
                    id: plan_id,
                    intent: intent.to_string(),
                    steps,
                    status: PlanStatus::Pending,
                    created_at: now,
                })
            }
            Err(_) => {
                // LLM 解析失败，返回空计划
                tracing::warn!("Failed to parse LLM plan response: {}", response);
                Ok(AgentPlan {
                    id: plan_id,
                    intent: intent.to_string(),
                    steps: vec![],
                    status: PlanStatus::Failed,
                    created_at: now,
                })
            }
        }
    }

    /// 验证计划是否合法
    pub fn validate(&self, plan: &AgentPlan) -> Vec<String> {
        let mut errors = Vec::new();

        for step in &plan.steps {
            // 检查工具是否存在
            if !self.available_tools.iter().any(|t| t.name == step.tool) {
                errors.push(format!("步骤 {} 使用了未知工具: {}", step.id, step.tool));
            }

            // 检查依赖是否存在
            for dep in &step.depends_on {
                if !plan.steps.iter().any(|s| &s.id == dep) {
                    errors.push(format!("步骤 {} 依赖了不存在的步骤: {}", step.id, dep));
                }
            }
        }

        errors
    }
}

impl Default for Planner {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rule_based_task_creation() {
        let planner = Planner::new();
        let plan = planner.try_rule_based("创建任务 完成项目文档");

        assert!(plan.is_some());
        let plan = plan.unwrap();
        assert_eq!(plan.steps.len(), 1);
        assert_eq!(plan.steps[0].tool, "create_entry");
    }

    #[test]
    fn test_rule_based_search() {
        let planner = Planner::new();
        let plan = planner.try_rule_based("搜索 会议记录");

        assert!(plan.is_some());
        let plan = plan.unwrap();
        assert_eq!(plan.steps[0].tool, "search_entries");
    }
}

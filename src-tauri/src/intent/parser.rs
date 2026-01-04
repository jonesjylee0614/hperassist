//! 意图解析器 (旧版，已废弃)
//!
//! **⚠️ DEPRECATED**: 此模块已废弃，请使用新的 SkillRouter 系统
//! 
//! 新架构位于 `crate::skill::router::SkillRouter`，提供：
//! - 两阶段路由（候选检索 + LLM 精排）
//! - 副作用门控
//! - 可扩展的 Skill 注册机制
//!
//! HTTP API:
//! - 旧版: `/api/ai/chat` (使用此模块)
//! - 新版: `/api/ai/chat/v2` (使用 SkillRouter)
//!
//! 此模块暂时保留以保持向后兼容，将在未来版本中移除。
//!
//! ---
//! 原始说明：
//! 使用 LLM 解析用户自然语言输入
//! 意图识别使用初级模型（qwen-turbo）以获得快速响应

use serde::Deserialize;
use crate::error::AppResult;
use crate::llm::cloud::bailian::{BailianClient, Message, get_api_key_from_env};
use crate::config::ModelTierConfig;
use super::types::*;

/// 意图解析器
pub struct IntentParser {
    /// 是否使用 LLM（否则仅使用规则匹配）
    use_llm: bool,
    /// 意图识别使用的模型（默认使用初级模型）
    intent_model: String,
}

impl IntentParser {
    /// 创建意图解析器，使用默认的初级模型
    pub fn new(use_llm: bool) -> Self {
        Self { 
            use_llm,
            intent_model: ModelTierConfig::default().basic,
        }
    }
    
    /// 创建意图解析器，指定意图识别模型
    pub fn with_model(use_llm: bool, model: String) -> Self {
        Self { 
            use_llm,
            intent_model: model,
        }
    }
    
    /// 从配置创建意图解析器
    pub fn from_config(use_llm: bool, config: &ModelTierConfig) -> Self {
        Self {
            use_llm,
            intent_model: config.basic.clone(),
        }
    }
    
    /// 解析用户输入，识别意图
    pub async fn parse(&self, input: &str) -> AppResult<IntentResult> {
        let input = input.trim();
        
        // 空输入
        if input.is_empty() {
            return Ok(IntentResult {
                intent: Intent::Help { topic: None },
                confidence: 1.0,
                raw_input: input.to_string(),
                suggested_response: Some("请输入你想做的事情，我可以帮你记录想法、搜索信息、管理任务等。".to_string()),
            });
        }
        
        // 先尝试规则匹配
        if let Some(result) = self.rule_based_parse(input) {
            return Ok(result);
        }
        
        // 如果启用 LLM，使用 LLM 解析
        if self.use_llm {
            return self.llm_parse(input).await;
        }
        
        // 默认当作对话处理
        Ok(IntentResult {
            intent: Intent::Conversation { message: input.to_string() },
            confidence: 0.5,
            raw_input: input.to_string(),
            suggested_response: None,
        })
    }
    
    /// 规则匹配解析
    fn rule_based_parse(&self, input: &str) -> Option<IntentResult> {
        let lower = input.to_lowercase();
        
        // 帮助 - 扩展识别范围
        if lower == "帮助" || lower == "help" || lower == "?" 
            || lower.contains("你能做什么") || lower.contains("能做什么")
            || lower.contains("what can you do") || lower.contains("你能帮我什么")
            || lower.contains("怎么用") || lower.contains("使用帮助")
            || lower.contains("功能介绍") || lower.contains("你会什么") {
            return Some(IntentResult {
                intent: Intent::Help { topic: None },
                confidence: 1.0,
                raw_input: input.to_string(),
                suggested_response: Some(self.help_message()),
            });
        }
        
        // 设置 - 自然语言识别
        if lower == "设置" || lower == "settings" || lower.contains("打开设置")
            || lower.contains("修改设置") || lower.contains("配置") {
            return Some(IntentResult {
                intent: Intent::SystemCommand { command: SystemCommand::OpenSettings },
                confidence: 0.95,
                raw_input: input.to_string(),
                suggested_response: Some("打开设置".to_string()),
            });
        }
        
        // 系统命令：以 / 开头
        if input.starts_with('/') {
            return self.parse_command(input);
        }
        
        // 搜索：以 ? 或 搜索/查找 开头
        if lower.starts_with('?') || lower.starts_with("搜索") || lower.starts_with("查找") || lower.starts_with("找") {
            let query = input
                .trim_start_matches('?')
                .trim_start_matches("搜索")
                .trim_start_matches("查找")
                .trim_start_matches("找")
                .trim();
            return Some(IntentResult {
                intent: Intent::Search { 
                    query: query.to_string(),
                    filters: None,
                },
                confidence: 0.9,
                raw_input: input.to_string(),
                suggested_response: Some(format!("正在搜索: {}", query)),
            });
        }
        
        // 查看记录 - 自然语言识别
        if lower.contains("有什么记录") || lower.contains("我的记录") || lower.contains("查看记录")
            || lower.contains("所有记录") || lower.contains("记录列表") || lower.contains("show records")
            || lower.contains("my entries") || lower.contains("what records") {
            return Some(IntentResult {
                intent: Intent::Search { 
                    query: String::new(),  // 空查询表示列出所有
                    filters: None,
                },
                confidence: 0.9,
                raw_input: input.to_string(),
                suggested_response: Some("获取记录列表".to_string()),
            });
        }
        
        // 任务列表：查看任务、我有哪些任务（强查询信号优先于创建）
        // 包含查询信号词：有什么/有哪些/查看/列出/显示/看看
        if lower.contains("任务列表") || lower.contains("查看任务") || lower.contains("我的任务") 
            || lower.contains("有哪些任务") || lower.contains("所有任务") || lower.contains("待办") 
            || lower.contains("todo") || lower == "任务" || lower.contains("list task")
            || lower.contains("my task") || lower.contains("show task")
            // 新增：查询信号词 + 任务
            || (lower.contains("任务") && (
                lower.contains("有什么") || lower.contains("有多少") || lower.contains("有几个")
                || lower.contains("列出") || lower.contains("显示") || lower.contains("看看")
                || lower.starts_with("什么任务") || lower.starts_with("哪些任务")
            )) {
            return Some(IntentResult {
                intent: Intent::ManageTask {
                    action: TaskAction::List,
                    task_id: None,
                    content: None,
                },
                confidence: 0.9,
                raw_input: input.to_string(),
                suggested_response: Some("获取任务列表".to_string()),
            });
        }
        
        // 任务：创建任务、完成任务
        if lower.contains("创建任务") || lower.contains("添加任务") || lower.contains("新任务") {
            let content = input
                .replace("创建任务", "")
                .replace("添加任务", "")
                .replace("新任务", "")
                .trim()
                .to_string();
            return Some(IntentResult {
                intent: Intent::ManageTask {
                    action: TaskAction::Create,
                    task_id: None,
                    content: if content.is_empty() { None } else { Some(content.clone()) },
                },
                confidence: 0.9,
                raw_input: input.to_string(),
                suggested_response: Some(format!("创建任务: {}", content)),
            });
        }
        
        // 记录：以 记/记录/想法/笔记 开头
        if lower.starts_with("记") || lower.starts_with("想法") || lower.starts_with("笔记") {
            let content = input
                .trim_start_matches("记录")
                .trim_start_matches("记")
                .trim_start_matches("想法")
                .trim_start_matches("笔记")
                .trim_start_matches(':')
                .trim_start_matches('：')
                .trim();
            return Some(IntentResult {
                intent: Intent::CreateEntry {
                    content: content.to_string(),
                    entry_type: Some(EntryType::Note),
                    security_level: None,
                },
                confidence: 0.85,
                raw_input: input.to_string(),
                suggested_response: Some("已记录".to_string()),
            });
        }
        
        // 日记
        if lower.starts_with("日记") || lower.contains("今天") && lower.contains("感") {
            let content = input
                .trim_start_matches("日记")
                .trim_start_matches(':')
                .trim_start_matches('：')
                .trim();
            return Some(IntentResult {
                intent: Intent::CreateEntry {
                    content: content.to_string(),
                    entry_type: Some(EntryType::Diary),
                    security_level: Some(2), // 日记默认私密
                },
                confidence: 0.85,
                raw_input: input.to_string(),
                suggested_response: Some("日记已记录".to_string()),
            });
        }
        
        // 洞察
        if lower.contains("总结") || lower.contains("洞察") || lower.contains("分析") {
            return Some(IntentResult {
                intent: Intent::GetInsight {
                    topic: None,
                    time_range: None,
                },
                confidence: 0.8,
                raw_input: input.to_string(),
                suggested_response: Some("正在生成洞察...".to_string()),
            });
        }
        
        None
    }
    
    /// 解析斜杠命令
    fn parse_command(&self, input: &str) -> Option<IntentResult> {
        let cmd = input.trim_start_matches('/').to_lowercase();
        let parts: Vec<&str> = cmd.split_whitespace().collect();
        
        match parts.first().map(|s| *s) {
            Some("settings") | Some("设置") => Some(IntentResult {
                intent: Intent::SystemCommand { command: SystemCommand::OpenSettings },
                confidence: 1.0,
                raw_input: input.to_string(),
                suggested_response: Some("打开设置".to_string()),
            }),
            Some("sync") | Some("同步") => Some(IntentResult {
                intent: Intent::SystemCommand { command: SystemCommand::Sync },
                confidence: 1.0,
                raw_input: input.to_string(),
                suggested_response: Some("开始同步".to_string()),
            }),
            Some("lock") | Some("锁定") => Some(IntentResult {
                intent: Intent::SystemCommand { command: SystemCommand::Lock },
                confidence: 1.0,
                raw_input: input.to_string(),
                suggested_response: Some("锁定应用".to_string()),
            }),
            Some("task") | Some("任务") => {
                let action = parts.get(1).map(|s| *s);
                match action {
                    Some("list") | Some("列表") => Some(IntentResult {
                        intent: Intent::ManageTask { 
                            action: TaskAction::List, 
                            task_id: None, 
                            content: None 
                        },
                        confidence: 1.0,
                        raw_input: input.to_string(),
                        suggested_response: Some("获取任务列表".to_string()),
                    }),
                    _ => Some(IntentResult {
                        intent: Intent::ManageTask { 
                            action: TaskAction::Create, 
                            task_id: None,
                            content: parts.get(1..).map(|p| p.join(" ")),
                        },
                        confidence: 0.9,
                        raw_input: input.to_string(),
                        suggested_response: None,
                    }),
                }
            }
            Some("search") | Some("搜索") => {
                let query = parts.get(1..).map(|p| p.join(" ")).unwrap_or_default();
                Some(IntentResult {
                    intent: Intent::Search { query, filters: None },
                    confidence: 1.0,
                    raw_input: input.to_string(),
                    suggested_response: None,
                })
            }
            Some("help") | Some("帮助") => Some(IntentResult {
                intent: Intent::Help { topic: parts.get(1).map(|s| s.to_string()) },
                confidence: 1.0,
                raw_input: input.to_string(),
                suggested_response: Some(self.help_message()),
            }),
            _ => None,
        }
    }
    
    /// 使用 LLM 解析意图
    async fn llm_parse(&self, input: &str) -> AppResult<IntentResult> {
        let api_key = match get_api_key_from_env() {
            Some(key) => key,
            None => {
                // 没有 API Key，回退到对话模式
                return Ok(IntentResult {
                    intent: Intent::Conversation { message: input.to_string() },
                    confidence: 0.5,
                    raw_input: input.to_string(),
                    suggested_response: None,
                });
            }
        };
        
        let client = BailianClient::new(&api_key);
        
        let prompt = format!(r#"你是一个意图识别助手。分析用户输入，返回 JSON 格式的意图。

可能的意图类型：
1. create_entry: 创建记录（想法、笔记、日记等）
2. search: 搜索信息
3. manage_task: 任务管理（创建、完成、列表）
4. get_insight: 获取洞察或总结
5. system_command: 系统命令（设置、同步等）
6. conversation: 普通对话
7. help: 帮助请求

用户输入: "{}"

返回格式（仅返回 JSON，不要其他内容）:
{{
  "type": "意图类型",
  "confidence": 0.0-1.0,
  "params": {{...}},
  "suggested_response": "建议回复"
}}
"#, input);
        
        let messages = vec![Message {
            role: "user".to_string(),
            content: prompt,
        }];
        
        // 使用配置的初级模型进行意图识别
        tracing::debug!("Intent recognition using model: {}", self.intent_model);
        match client.chat(&self.intent_model, messages, 0.3, Some(500)).await {
            Ok((response, _)) => {
                // 尝试解析 LLM 响应
                if let Ok(parsed) = self.parse_llm_response(&response, input) {
                    return Ok(parsed);
                }
                
                // 解析失败，当作对话
                Ok(IntentResult {
                    intent: Intent::Conversation { message: input.to_string() },
                    confidence: 0.5,
                    raw_input: input.to_string(),
                    suggested_response: Some(response),
                })
            }
            Err(e) => {
                tracing::warn!("LLM intent parsing failed: {}", e);
                Ok(IntentResult {
                    intent: Intent::Conversation { message: input.to_string() },
                    confidence: 0.5,
                    raw_input: input.to_string(),
                    suggested_response: None,
                })
            }
        }
    }
    
    /// 解析 LLM 响应
    fn parse_llm_response(&self, response: &str, raw_input: &str) -> Result<IntentResult, ()> {
        #[derive(Deserialize)]
        struct LLMResponse {
            #[serde(rename = "type")]
            intent_type: String,
            confidence: f32,
            params: Option<serde_json::Value>,
            suggested_response: Option<String>,
        }
        
        let parsed: LLMResponse = serde_json::from_str(response.trim()).map_err(|_| ())?;
        
        let intent = match parsed.intent_type.as_str() {
            "create_entry" => {
                let content = parsed.params
                    .as_ref()
                    .and_then(|p| p.get("content"))
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| raw_input.to_string());
                Intent::CreateEntry { 
                    content, 
                    entry_type: None, 
                    security_level: None 
                }
            }
            "search" => {
                let query = parsed.params
                    .as_ref()
                    .and_then(|p| p.get("query"))
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| raw_input.to_string());
                Intent::Search { query, filters: None }
            }
            "manage_task" => {
                let action_str = parsed.params
                    .as_ref()
                    .and_then(|p| p.get("action"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("create");
                let action = match action_str {
                    "complete" => TaskAction::Complete,
                    "update" => TaskAction::Update,
                    "delete" => TaskAction::Delete,
                    "list" => TaskAction::List,
                    _ => TaskAction::Create,
                };
                let content = parsed.params
                    .as_ref()
                    .and_then(|p| p.get("content"))
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());
                Intent::ManageTask { action, task_id: None, content }
            }
            "get_insight" => {
                let topic = parsed.params
                    .as_ref()
                    .and_then(|p| p.get("topic"))
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());
                Intent::GetInsight { topic, time_range: None }
            }
            "help" => Intent::Help { topic: None },
            _ => Intent::Conversation { message: raw_input.to_string() },
        };
        
        Ok(IntentResult {
            intent,
            confidence: parsed.confidence,
            raw_input: raw_input.to_string(),
            suggested_response: parsed.suggested_response,
        })
    }
    
    /// 帮助消息
    fn help_message(&self) -> String {
        r#"👋 你好！我是 HyperAssist，你的智能个人助手。

我可以帮你：
📝 记录想法 - 直接告诉我你想记什么
🔍 搜索信息 - 问我"找找关于XX的内容"
✅ 管理任务 - 说"创建任务..."或"我有什么任务"
💡 获取洞察 - 问我"总结一下本周"

只需要用自然语言和我交流，不需要记忆任何命令。

有什么我可以帮你的吗？"#.to_string()
    }
}

impl Default for IntentParser {
    fn default() -> Self {
        Self {
            use_llm: true,
            intent_model: ModelTierConfig::default().basic, // 默认使用初级模型
        }
    }
}


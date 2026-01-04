//! Agent 相关命令
//!
//! 包括模型配置、Agent 列表、任务复杂度评估等

use serde::{Deserialize, Serialize};
use crate::config::{ModelTier, ModelTierConfig};
use crate::llm::router::{ModelRouter, ModelTierInfo, ComplexityAssessment};
use crate::agent::planner::Planner;

/// Agent 工具定义（用于前端展示）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentToolInfo {
    pub name: String,
    pub description: String,
    pub risk_level: String,
    pub parameters: Vec<ToolParameter>,
}

/// 工具参数定义
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolParameter {
    pub name: String,
    pub param_type: String,
    pub description: String,
    pub required: bool,
}

/// 获取可用的 Agent 工具列表
#[tauri::command]
pub fn get_agent_tools() -> Vec<AgentToolInfo> {
    vec![
        AgentToolInfo {
            name: "create_entry".to_string(),
            description: "创建新的记录条目".to_string(),
            risk_level: "R1 (可写)".to_string(),
            parameters: vec![
                ToolParameter {
                    name: "content".to_string(),
                    param_type: "string".to_string(),
                    description: "条目内容".to_string(),
                    required: true,
                },
                ToolParameter {
                    name: "entry_type".to_string(),
                    param_type: "string".to_string(),
                    description: "条目类型 (task/diary/idea/knowledge)".to_string(),
                    required: false,
                },
            ],
        },
        AgentToolInfo {
            name: "search_entries".to_string(),
            description: "搜索记录条目".to_string(),
            risk_level: "R0 (只读)".to_string(),
            parameters: vec![
                ToolParameter {
                    name: "query".to_string(),
                    param_type: "string".to_string(),
                    description: "搜索关键词".to_string(),
                    required: true,
                },
                ToolParameter {
                    name: "entry_type".to_string(),
                    param_type: "string".to_string(),
                    description: "条目类型过滤".to_string(),
                    required: false,
                },
            ],
        },
        AgentToolInfo {
            name: "update_entry".to_string(),
            description: "更新记录条目".to_string(),
            risk_level: "R1 (可写)".to_string(),
            parameters: vec![
                ToolParameter {
                    name: "id".to_string(),
                    param_type: "string".to_string(),
                    description: "条目 ID".to_string(),
                    required: true,
                },
                ToolParameter {
                    name: "content".to_string(),
                    param_type: "string".to_string(),
                    description: "新内容".to_string(),
                    required: false,
                },
                ToolParameter {
                    name: "status".to_string(),
                    param_type: "string".to_string(),
                    description: "状态 (active/completed/archived)".to_string(),
                    required: false,
                },
            ],
        },
        AgentToolInfo {
            name: "send_notification".to_string(),
            description: "发送通知提醒".to_string(),
            risk_level: "R0 (只读)".to_string(),
            parameters: vec![
                ToolParameter {
                    name: "title".to_string(),
                    param_type: "string".to_string(),
                    description: "通知标题".to_string(),
                    required: true,
                },
                ToolParameter {
                    name: "body".to_string(),
                    param_type: "string".to_string(),
                    description: "通知内容".to_string(),
                    required: true,
                },
            ],
        },
        AgentToolInfo {
            name: "schedule_reminder".to_string(),
            description: "设置定时提醒".to_string(),
            risk_level: "R1 (可写)".to_string(),
            parameters: vec![
                ToolParameter {
                    name: "message".to_string(),
                    param_type: "string".to_string(),
                    description: "提醒内容".to_string(),
                    required: true,
                },
                ToolParameter {
                    name: "time".to_string(),
                    param_type: "string".to_string(),
                    description: "提醒时间 (ISO8601)".to_string(),
                    required: true,
                },
            ],
        },
        AgentToolInfo {
            name: "generate_summary".to_string(),
            description: "生成内容摘要".to_string(),
            risk_level: "R0 (只读)".to_string(),
            parameters: vec![
                ToolParameter {
                    name: "entry_ids".to_string(),
                    param_type: "array".to_string(),
                    description: "条目ID列表".to_string(),
                    required: true,
                },
                ToolParameter {
                    name: "summary_type".to_string(),
                    param_type: "string".to_string(),
                    description: "摘要类型 (daily/weekly/custom)".to_string(),
                    required: false,
                },
            ],
        },
    ]
}

/// 获取模型级别配置信息
#[tauri::command]
pub fn get_model_tiers() -> Vec<ModelTierInfo> {
    let router = ModelRouter::default();
    router.get_tier_info()
}

/// 获取当前模型配置
#[tauri::command]
pub fn get_model_config() -> ModelTierConfig {
    ModelTierConfig::default()
}

/// 更新模型配置
#[derive(Debug, Deserialize)]
pub struct UpdateModelConfigRequest {
    pub basic: Option<String>,
    pub standard: Option<String>,
    pub advanced: Option<String>,
}

#[tauri::command]
pub fn update_model_config(request: UpdateModelConfigRequest) -> Result<ModelTierConfig, String> {
    // 这里应该保存到配置文件，目前返回更新后的配置
    let mut config = ModelTierConfig::default();
    
    if let Some(basic) = request.basic {
        config.basic = basic;
    }
    if let Some(standard) = request.standard {
        config.standard = standard;
    }
    if let Some(advanced) = request.advanced {
        config.advanced = advanced;
    }
    
    // TODO: 保存到配置文件
    tracing::info!("Model config updated: {:?}", config);
    
    Ok(config)
}

/// 评估任务复杂度
#[tauri::command]
pub fn assess_task_complexity(intent: String, estimated_steps: Option<usize>) -> ComplexityAssessment {
    let router = ModelRouter::default();
    router.assess_agent_complexity(&intent, estimated_steps.unwrap_or(3))
}

/// 获取推荐的模型
#[derive(Debug, Serialize)]
pub struct ModelRecommendation {
    pub model: String,
    pub tier: ModelTier,
    pub assessment: ComplexityAssessment,
}

#[tauri::command]
pub fn get_recommended_model(intent: String, estimated_steps: Option<usize>) -> ModelRecommendation {
    let planner = Planner::new();
    let (model, assessment) = planner.get_recommended_model(&intent, estimated_steps.unwrap_or(3));
    
    ModelRecommendation {
        model: model.to_string(),
        tier: assessment.recommended_tier,
        assessment,
    }
}


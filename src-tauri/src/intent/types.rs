//! 意图相关类型定义

use serde::{Deserialize, Serialize};

/// 用户意图类型
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Intent {
    /// 创建记录
    CreateEntry {
        content: String,
        entry_type: Option<EntryType>,
        security_level: Option<i32>,
    },
    /// 搜索
    Search {
        query: String,
        filters: Option<SearchFilters>,
    },
    /// 任务管理
    ManageTask {
        action: TaskAction,
        task_id: Option<String>,
        content: Option<String>,
    },
    /// 获取洞察
    GetInsight {
        topic: Option<String>,
        time_range: Option<String>,
    },
    /// 系统命令
    SystemCommand {
        command: SystemCommand,
    },
    /// 对话（无法识别为具体意图时）
    Conversation {
        message: String,
    },
    /// 帮助
    Help {
        topic: Option<String>,
    },
}

/// 记录类型
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntryType {
    Idea,
    Task,
    Diary,
    Knowledge,
    Emotion,
    Note,
}

impl Default for EntryType {
    fn default() -> Self {
        Self::Note
    }
}

/// 搜索过滤器
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SearchFilters {
    pub entry_type: Option<EntryType>,
    pub time_range: Option<String>,
    pub security_level: Option<i32>,
}

/// 任务操作
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskAction {
    Create,
    Complete,
    Update,
    Delete,
    List,
}

/// 系统命令
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SystemCommand {
    ShowMain,
    HideAICommand,
    OpenSettings,
    Sync,
    Lock,
}

/// 意图解析结果
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntentResult {
    /// 解析出的意图
    pub intent: Intent,
    /// 置信度 (0-1)
    pub confidence: f32,
    /// 原始输入
    pub raw_input: String,
    /// 建议的回复（预览）
    pub suggested_response: Option<String>,
}

/// 意图执行结果
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionResult {
    /// 是否成功
    pub success: bool,
    /// 执行结果消息
    pub message: String,
    /// 返回的数据
    pub data: Option<serde_json::Value>,
    /// 后续建议
    pub suggestions: Vec<String>,
}


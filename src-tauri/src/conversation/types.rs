//! 对话状态机类型定义

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// 对话状态机状态
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversationState {
    /// 等待输入（无活动流程）
    Idle,
    /// 解析意图 + 提取实体（不执行）
    IntentClassify,
    /// 意图/槽位不确定 → 澄清
    Disambiguate,
    /// 生成可执行计划
    Plan,
    /// 执行工具/写入 Workspace
    Execute,
    /// 明确反馈 + 下一步建议
    Confirm,
}

impl Default for ConversationState {
    fn default() -> Self {
        Self::Idle
    }
}

/// 会话模式
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionMode {
    /// 普通对话
    Chat,
    /// OS 控制模式（执行命令）
    OsControl,
    /// 流程中（多步骤任务）
    InFlow,
}

impl Default for SessionMode {
    fn default() -> Self {
        Self::Chat
    }
}

/// 意图领域
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IntentDomain {
    Task,     // 任务
    Calendar, // 日历
    Note,     // 记录
    Entry,    // 记录/条目（通用）
    Search,   // 检索
    Device,   // 设备/设置
    Chat,     // 闲聊/问答
    System,   // 系统操作
    Unknown,  // 未知
}

impl Default for IntentDomain {
    fn default() -> Self {
        Self::Unknown
    }
}

/// 意图动作
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IntentAction {
    Create,
    Update,
    Delete,
    Complete,
    List,
    Query,
    Snooze,
    None, // 纯对话
}

impl Default for IntentAction {
    fn default() -> Self {
        Self::None
    }
}

impl IntentAction {
    /// 是否是写操作
    pub fn is_write_operation(&self) -> bool {
        matches!(
            self,
            Self::Create | Self::Update | Self::Delete | Self::Complete
        )
    }

    /// 是否是只读操作
    pub fn is_read_only(&self) -> bool {
        matches!(self, Self::List | Self::Query | Self::None)
    }
}

/// 风险等级
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RiskLevel {
    /// R0: 只读操作，无风险
    R0 = 0,
    /// R1: 低风险写入（创建 Note、无提醒任务）
    R1 = 1,
    /// R2: 中风险（创建带提醒任务、修改任务）
    R2 = 2,
    /// R3: 高风险（删除、完成、日程冲突）
    R3 = 3,
}

impl Default for RiskLevel {
    fn default() -> Self {
        Self::R0
    }
}

/// 槽位来源
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SlotSource {
    /// 从输入提取
    Extracted,
    /// 使用默认值
    Default,
    /// 从上下文推断
    Inferred,
    /// 用户确认
    UserConfirmed,
    /// 用户直接输入
    UserInput,
    /// 通过澄清获得
    Clarified,
}

/// 槽位值
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlotValue {
    pub value: serde_json::Value,
    pub confidence: f32,
    pub source: SlotSource,
}

/// 缺失槽位
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MissingSlot {
    pub name: String,
    pub is_required: bool,
    pub description: String,
    pub default_value: Option<serde_json::Value>,
}

/// 意图候选
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntentCandidate {
    pub domain: IntentDomain,
    pub action: IntentAction,
    pub confidence: f32,
    pub reasoning: String,
}

/// 意图定义 V2（带置信度和不确定性）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntentV2 {
    /// 唯一 ID
    pub id: String,
    /// 关联的 Trace ID
    pub trace_id: String,

    // === 意图分类 ===
    /// 领域
    pub domain: IntentDomain,
    /// 动作
    pub action: IntentAction,
    /// 对象类型
    pub object: Option<String>,

    // === 槽位 ===
    /// 提取的槽位
    pub slots: HashMap<String, SlotValue>,
    /// 缺失的槽位
    pub missing_slots: Vec<MissingSlot>,

    // === 不确定性 ===
    /// 置信度 (0.0 - 1.0)
    pub confidence: f32,
    /// 是否需要澄清
    pub needs_disambiguation: bool,
    /// 澄清原因
    pub disambiguation_reasons: Vec<String>,
    /// 候选意图（Top-K）
    pub candidates: Option<Vec<IntentCandidate>>,

    // === 元数据 ===
    /// 原始输入
    pub original_input: String,
    /// LLM 推理过程
    pub reasoning: Option<String>,
    /// 分类耗时（ms）
    pub classify_duration_ms: u64,
}

impl Default for IntentV2 {
    fn default() -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            trace_id: String::new(),
            domain: IntentDomain::Unknown,
            action: IntentAction::None,
            object: None,
            slots: HashMap::new(),
            missing_slots: Vec::new(),
            confidence: 0.0,
            needs_disambiguation: false,
            disambiguation_reasons: Vec::new(),
            candidates: None,
            original_input: String::new(),
            reasoning: None,
            classify_duration_ms: 0,
        }
    }
}

/// 澄清选项
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClarificationOption {
    pub label: String,
    pub value: String,
    pub is_default: bool,
}

/// 超时处理策略
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClarificationTimeout {
    /// 使用默认值
    UseDefault,
    /// 取消操作
    Cancel,
    /// 再问一次
    AskAgain,
}

/// 澄清请求
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClarificationRequest {
    /// 问题文本
    pub question: String,
    /// 可选选项
    pub options: Vec<ClarificationOption>,
    /// 默认选项
    pub default_option: Option<String>,
    /// 超时处理策略
    pub timeout_action: ClarificationTimeout,
}

/// 确认消息类型
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ConfirmationMessage {
    /// 无需确认
    None,
    /// 简单确认
    Simple {
        message: String,
        options: Vec<String>,
    },
    /// 详细确认（显示变更）
    Detailed {
        message: String,
        changes: Vec<String>,
        options: Vec<String>,
    },
    /// 关键确认（高风险）
    Critical {
        message: String,
        changes: Vec<String>,
        warnings: Vec<String>,
        options: Vec<String>,
    },
}

impl ConfirmationMessage {
    pub fn none() -> Self {
        Self::None
    }

    pub fn simple(message: String, options: Vec<String>) -> Self {
        Self::Simple { message, options }
    }

    pub fn detailed(message: String, changes: Vec<String>, options: Vec<String>) -> Self {
        Self::Detailed {
            message,
            changes,
            options,
        }
    }

    pub fn critical(
        message: String,
        changes: Vec<String>,
        warnings: Vec<String>,
        options: Vec<String>,
    ) -> Self {
        Self::Critical {
            message,
            changes,
            warnings,
            options,
        }
    }
}

/// Orchestrator 响应类型
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum OrchestratorResponse {
    /// 纯对话回复
    Chat { message: String },
    /// 需要澄清
    Clarification { request: ClarificationRequest },
    /// 需要确认
    ConfirmationRequired {
        confirmation: ConfirmationMessage,
        pending_effects: Vec<String>,
    },
    /// 执行结果
    ExecutionResult {
        success: bool,
        message: String,
        effects: Vec<String>,
    },
    /// 计划错误
    PlanError { errors: Vec<String> },
    /// 已取消
    Cancelled { message: String },
}

impl OrchestratorResponse {
    pub fn chat(message: &str) -> Self {
        Self::Chat {
            message: message.to_string(),
        }
    }

    pub fn clarification(request: ClarificationRequest) -> Self {
        Self::Clarification { request }
    }

    pub fn cancelled() -> Self {
        Self::Cancelled {
            message: "好的，已取消".to_string(),
        }
    }
}

/// Session 上下文（用于 Guard 条件判断）
#[derive(Debug, Clone)]
pub struct SessionContext {
    pub session_id: String,
    pub mode: SessionMode,
    pub fsm_state: ConversationState,
    pub has_active_flow: bool,
    pub list_context_type: Option<String>,
}

impl From<&crate::session::Session> for SessionContext {
    fn from(session: &crate::session::Session) -> Self {
        Self {
            session_id: session.id.clone(),
            mode: SessionMode::Chat, // TODO: 从 Session 获取
            fsm_state: ConversationState::Idle, // TODO: 从 Session 获取
            has_active_flow: false,
            list_context_type: session.list_context.as_ref().map(|c| c.list_type.clone()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_intent_action_is_write() {
        assert!(IntentAction::Create.is_write_operation());
        assert!(IntentAction::Update.is_write_operation());
        assert!(IntentAction::Delete.is_write_operation());
        assert!(!IntentAction::List.is_write_operation());
        assert!(!IntentAction::Query.is_write_operation());
    }

    #[test]
    fn test_risk_level_ordering() {
        assert!(RiskLevel::R0 < RiskLevel::R1);
        assert!(RiskLevel::R1 < RiskLevel::R2);
        assert!(RiskLevel::R2 < RiskLevel::R3);
    }
}


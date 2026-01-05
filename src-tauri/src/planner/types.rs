//! Plan Schema - 强类型意图结构
//!
//! 这是"最优美架构"的核心：LLM 输出结构化 Plan，明确区分 READ/WRITE
//! 
//! 架构要点：
//! - `IntentKind` 在类型层面分叉 READ/WRITE
//! - `Plan` 包含完整的执行计划信息
//! - 任何操作都可以追溯到具体的 Plan

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

// ============================================================================
// Intent Kind - 意图类别（类型层面分叉）
// ============================================================================

/// 意图类别 - READ 和 WRITE 是类型层面的分叉
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum IntentKind {
    /// 只读操作：查询、列表、搜索、获取
    Read,
    /// 写操作：创建、更新、删除、完成
    Write,
}

impl std::fmt::Display for IntentKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            IntentKind::Read => write!(f, "READ"),
            IntentKind::Write => write!(f, "WRITE"),
        }
    }
}

// ============================================================================
// Operations - 操作类型
// ============================================================================

/// 读操作类型
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum ReadOperation {
    /// 列出（分页）
    List,
    /// 获取单个
    Get,
    /// 搜索
    Search,
    /// 聚合/统计
    Aggregate,
}

/// 写操作类型
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum WriteOperation {
    /// 创建
    Create,
    /// 更新
    Update,
    /// 删除
    Delete,
    /// 完成（标记完成）
    Complete,
}

/// 操作类型（统一枚举，用于门控判断）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Operation {
    Read(ReadOperation),
    Write(WriteOperation),
}

impl Operation {
    /// 获取意图类别
    pub fn kind(&self) -> IntentKind {
        match self {
            Operation::Read(_) => IntentKind::Read,
            Operation::Write(_) => IntentKind::Write,
        }
    }

    /// 是否是高风险操作
    pub fn is_high_risk(&self) -> bool {
        matches!(
            self,
            Operation::Write(WriteOperation::Delete) | Operation::Write(WriteOperation::Update)
        )
    }
}

// ============================================================================
// Target - 操作目标
// ============================================================================

/// 资源类型
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResourceType {
    Task,
    Entry,
    CalendarEvent,
    Setting,
}

impl std::fmt::Display for ResourceType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ResourceType::Task => write!(f, "task"),
            ResourceType::Entry => write!(f, "entry"),
            ResourceType::CalendarEvent => write!(f, "calendar_event"),
            ResourceType::Setting => write!(f, "setting"),
        }
    }
}

/// 操作目标
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Target {
    /// 资源类型
    pub resource_type: ResourceType,
    /// 资源 ID（用于 GET/UPDATE/DELETE/COMPLETE）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resource_id: Option<String>,
    /// 过滤条件（用于 LIST/SEARCH）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filters: Option<TargetFilters>,
}

/// 过滤条件
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TargetFilters {
    /// 关键词搜索
    #[serde(skip_serializing_if = "Option::is_none")]
    pub keyword: Option<String>,
    /// 状态过滤
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    /// 时间范围开始
    #[serde(skip_serializing_if = "Option::is_none")]
    pub time_start: Option<i64>,
    /// 时间范围结束
    #[serde(skip_serializing_if = "Option::is_none")]
    pub time_end: Option<i64>,
    /// 分页：页码
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page: Option<u32>,
    /// 分页：每页数量
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page_size: Option<u32>,
}

// ============================================================================
// Plan - 结构化执行计划
// ============================================================================

/// 执行计划 - LLM 输出的结构化 JSON
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Plan {
    /// 意图类别（READ/WRITE）
    pub intent_kind: IntentKind,
    /// 读操作（当 intent_kind == READ 时有效）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub read_operation: Option<ReadOperation>,
    /// 写操作（当 intent_kind == WRITE 时有效）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub write_operation: Option<WriteOperation>,
    /// 操作目标
    pub target: Target,
    /// 操作参数（创建/更新时的字段）
    #[serde(default)]
    pub args: HashMap<String, serde_json::Value>,
    /// 是否需要确认（高风险写操作默认 true）
    #[serde(default)]
    pub requires_confirmation: bool,
    /// LLM 的推理说明
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reasoning: Option<String>,
    /// 置信度 (0.0 - 1.0)
    #[serde(default = "default_confidence")]
    pub confidence: f32,
}

fn default_confidence() -> f32 {
    0.8
}

impl Plan {
    /// 获取统一的 Operation
    pub fn operation(&self) -> Option<Operation> {
        match self.intent_kind {
            IntentKind::Read => self.read_operation.map(Operation::Read),
            IntentKind::Write => self.write_operation.map(Operation::Write),
        }
    }

    /// 是否需要资源 ID
    pub fn requires_resource_id(&self) -> bool {
        matches!(
            self.operation(),
            Some(Operation::Read(ReadOperation::Get))
                | Some(Operation::Write(WriteOperation::Update))
                | Some(Operation::Write(WriteOperation::Delete))
                | Some(Operation::Write(WriteOperation::Complete))
        )
    }

    /// 验证 Plan 是否完整
    pub fn validate(&self) -> Result<(), PlanValidationError> {
        // 检查操作是否与意图类别匹配
        match self.intent_kind {
            IntentKind::Read => {
                if self.read_operation.is_none() {
                    return Err(PlanValidationError::MissingOperation("READ 意图缺少 read_operation".to_string()));
                }
                if self.write_operation.is_some() {
                    return Err(PlanValidationError::OperationMismatch("READ 意图不应该有 write_operation".to_string()));
                }
            }
            IntentKind::Write => {
                if self.write_operation.is_none() {
                    return Err(PlanValidationError::MissingOperation("WRITE 意图缺少 write_operation".to_string()));
                }
                if self.read_operation.is_some() {
                    return Err(PlanValidationError::OperationMismatch("WRITE 意图不应该有 read_operation".to_string()));
                }
            }
        }

        // 检查是否需要资源 ID
        if self.requires_resource_id() && self.target.resource_id.is_none() {
            return Err(PlanValidationError::MissingTarget(
                format!("{:?} 操作需要指定 resource_id", self.operation())
            ));
        }

        Ok(())
    }
}

/// Plan 验证错误
#[derive(Debug, Clone)]
pub enum PlanValidationError {
    /// 缺少操作
    MissingOperation(String),
    /// 操作与意图类别不匹配
    OperationMismatch(String),
    /// 缺少目标
    MissingTarget(String),
}

impl std::fmt::Display for PlanValidationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PlanValidationError::MissingOperation(msg) => write!(f, "缺少操作: {}", msg),
            PlanValidationError::OperationMismatch(msg) => write!(f, "操作不匹配: {}", msg),
            PlanValidationError::MissingTarget(msg) => write!(f, "缺少目标: {}", msg),
        }
    }
}

impl std::error::Error for PlanValidationError {}

// ============================================================================
// Guard Decision - 门控决策
// ============================================================================

/// 门控决策 - 三态输出
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "decision", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum GuardDecision {
    /// 执行读操作
    ExecuteRead {
        plan: Plan,
    },
    /// 执行写操作
    ExecuteWrite {
        plan: Plan,
        /// 确认令牌（用于二次确认）
        #[serde(skip_serializing_if = "Option::is_none")]
        confirmation_token: Option<String>,
    },
    /// 需要澄清
    Clarify {
        /// 追问问题
        question: String,
        /// 候选选项
        options: Vec<ClarifyOption>,
        /// 原始输入
        original_input: String,
        /// 部分解析的 Plan（用于继续）
        partial_plan: Option<Plan>,
    },
}

/// 澄清选项
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClarifyOption {
    /// 选项标签
    pub label: String,
    /// 选项值
    pub value: String,
    /// 示例输入
    #[serde(skip_serializing_if = "Option::is_none")]
    pub example: Option<String>,
}

// ============================================================================
// Execution Result - 执行结果
// ============================================================================

/// 执行结果
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionResult {
    /// 是否成功
    pub success: bool,
    /// 消息
    pub message: String,
    /// 数据（查询结果或创建的资源）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<serde_json::Value>,
    /// 建议的后续操作
    #[serde(default)]
    pub suggestions: Vec<String>,
    /// 需要继续追问（用于澄清流程）
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_question: Option<NextQuestion>,
}

/// 后续问题
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NextQuestion {
    /// 问题
    pub question: String,
    /// 选项
    pub options: Vec<ClarifyOption>,
}

// ============================================================================
// Trace - 可观测性
// ============================================================================

/// 执行追踪
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionTrace {
    /// 追踪 ID
    pub trace_id: String,
    /// 会话 ID
    pub session_id: String,
    /// 用户输入
    pub input: String,
    /// LLM 生成的 Plan
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plan: Option<Plan>,
    /// 门控决策
    #[serde(skip_serializing_if = "Option::is_none")]
    pub guard_decision: Option<GuardDecisionLog>,
    /// 执行结果
    #[serde(skip_serializing_if = "Option::is_none")]
    pub execution_result: Option<ExecutionResult>,
    /// 开始时间
    pub start_time: i64,
    /// 结束时间
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_time: Option<i64>,
    /// 错误信息
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// 门控决策日志
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuardDecisionLog {
    /// 决策类型
    pub decision_type: String,
    /// 原因
    pub reason: String,
    /// 是否被拦截
    pub blocked: bool,
    /// 拦截原因
    #[serde(skip_serializing_if = "Option::is_none")]
    pub block_reason: Option<String>,
}

impl ExecutionTrace {
    /// 创建新的追踪
    pub fn new(session_id: &str, input: &str) -> Self {
        Self {
            trace_id: uuid::Uuid::new_v4().to_string(),
            session_id: session_id.to_string(),
            input: input.to_string(),
            plan: None,
            guard_decision: None,
            execution_result: None,
            start_time: chrono::Utc::now().timestamp_millis(),
            end_time: None,
            error: None,
        }
    }

    /// 设置 Plan
    pub fn with_plan(mut self, plan: Plan) -> Self {
        self.plan = Some(plan);
        self
    }

    /// 设置门控决策
    pub fn with_guard_decision(mut self, decision_type: &str, reason: &str, blocked: bool) -> Self {
        self.guard_decision = Some(GuardDecisionLog {
            decision_type: decision_type.to_string(),
            reason: reason.to_string(),
            blocked,
            block_reason: None,
        });
        self
    }

    /// 设置执行结果
    pub fn with_result(mut self, result: ExecutionResult) -> Self {
        self.execution_result = Some(result);
        self.end_time = Some(chrono::Utc::now().timestamp_millis());
        self
    }

    /// 设置错误
    pub fn with_error(mut self, error: &str) -> Self {
        self.error = Some(error.to_string());
        self.end_time = Some(chrono::Utc::now().timestamp_millis());
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_plan_validation_read() {
        let plan = Plan {
            intent_kind: IntentKind::Read,
            read_operation: Some(ReadOperation::List),
            write_operation: None,
            target: Target {
                resource_type: ResourceType::Task,
                resource_id: None,
                filters: None,
            },
            args: HashMap::new(),
            requires_confirmation: false,
            reasoning: None,
            confidence: 0.9,
        };

        assert!(plan.validate().is_ok());
    }

    #[test]
    fn test_plan_validation_write_needs_id() {
        let plan = Plan {
            intent_kind: IntentKind::Write,
            read_operation: None,
            write_operation: Some(WriteOperation::Update),
            target: Target {
                resource_type: ResourceType::Task,
                resource_id: None, // 缺少 ID
                filters: None,
            },
            args: HashMap::new(),
            requires_confirmation: true,
            reasoning: None,
            confidence: 0.9,
        };

        assert!(plan.validate().is_err());
    }

    #[test]
    fn test_intent_kind_display() {
        assert_eq!(IntentKind::Read.to_string(), "READ");
        assert_eq!(IntentKind::Write.to_string(), "WRITE");
    }
}

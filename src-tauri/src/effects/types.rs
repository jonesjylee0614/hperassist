//! Effects 类型定义

use serde::{Deserialize, Serialize};

/// Effect 操作类型
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EffectOperation {
    Create,
    Update,
    Delete,
    Complete,
}

/// Effect 执行状态
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EffectStatus {
    /// 待执行
    Pending,
    /// 等待确认
    AwaitingConfirm,
    /// 执行中
    Executing,
    /// 已完成
    Completed,
    /// 失败
    Failed,
    /// 已回滚
    RolledBack,
}

impl Default for EffectStatus {
    fn default() -> Self {
        Self::Pending
    }
}

/// 副作用定义
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Effect {
    /// Effect ID
    pub id: String,
    /// 关联的 Plan ID
    pub plan_id: String,
    /// 关联的 Trace ID
    pub trace_id: String,
    /// 关联的 Session ID
    pub session_id: String,

    // === 操作定义 ===
    /// 操作类型
    pub operation: EffectOperation,
    /// 目标资源类型（entry, task, calendar_event 等）
    pub resource_type: String,
    /// 目标资源 ID（更新/删除时）
    pub resource_id: Option<String>,
    /// 操作数据
    pub data: serde_json::Value,

    // === 确认状态 ===
    /// 是否需要用户确认
    pub requires_confirmation: bool,
    /// 用户是否已确认
    pub user_confirmed: bool,
    /// 确认时间
    pub confirmed_at: Option<i64>,

    // === 执行状态 ===
    /// 执行状态
    pub status: EffectStatus,
    /// 执行时间
    pub executed_at: Option<i64>,
    /// 错误信息
    pub error: Option<String>,

    // === 回滚支持 ===
    /// 回滚数据（执行前的快照）
    pub rollback_data: Option<serde_json::Value>,
    /// 是否已回滚
    pub rolled_back: bool,

    // === 审计 ===
    /// 来源（assistant/user/system）
    pub source: String,
    /// 创建时间
    pub created_at: i64,
}

impl Effect {
    /// 创建新的 Effect
    pub fn new(
        plan_id: &str,
        trace_id: &str,
        session_id: &str,
        operation: EffectOperation,
        resource_type: &str,
        data: serde_json::Value,
    ) -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            plan_id: plan_id.to_string(),
            trace_id: trace_id.to_string(),
            session_id: session_id.to_string(),
            operation,
            resource_type: resource_type.to_string(),
            resource_id: None,
            data,
            requires_confirmation: false,
            user_confirmed: false,
            confirmed_at: None,
            status: EffectStatus::Pending,
            executed_at: None,
            error: None,
            rollback_data: None,
            rolled_back: false,
            source: "assistant".to_string(),
            created_at: chrono::Utc::now().timestamp_millis(),
        }
    }

    /// 设置资源 ID（用于更新/删除）
    pub fn with_resource_id(mut self, resource_id: &str) -> Self {
        self.resource_id = Some(resource_id.to_string());
        self
    }

    /// 设置需要确认
    pub fn with_confirmation_required(mut self) -> Self {
        self.requires_confirmation = true;
        self.status = EffectStatus::AwaitingConfirm;
        self
    }

    /// 设置来源
    pub fn with_source(mut self, source: &str) -> Self {
        self.source = source.to_string();
        self
    }

    /// 标记为已确认
    pub fn confirm(&mut self) {
        self.user_confirmed = true;
        self.confirmed_at = Some(chrono::Utc::now().timestamp_millis());
        if self.status == EffectStatus::AwaitingConfirm {
            self.status = EffectStatus::Pending;
        }
    }

    /// 标记为执行中
    pub fn mark_executing(&mut self) {
        self.status = EffectStatus::Executing;
    }

    /// 标记为完成
    pub fn mark_completed(&mut self) {
        self.status = EffectStatus::Completed;
        self.executed_at = Some(chrono::Utc::now().timestamp_millis());
    }

    /// 标记为失败
    pub fn mark_failed(&mut self, error: &str) {
        self.status = EffectStatus::Failed;
        self.error = Some(error.to_string());
        self.executed_at = Some(chrono::Utc::now().timestamp_millis());
    }

    /// 设置回滚数据
    pub fn set_rollback_data(&mut self, data: serde_json::Value) {
        self.rollback_data = Some(data);
    }

    /// 标记为已回滚
    pub fn mark_rolled_back(&mut self) {
        self.rolled_back = true;
        self.status = EffectStatus::RolledBack;
    }

    /// 是否可以执行
    pub fn can_execute(&self) -> bool {
        if self.requires_confirmation && !self.user_confirmed {
            return false;
        }
        matches!(self.status, EffectStatus::Pending)
    }

    /// 是否可以回滚
    pub fn can_rollback(&self) -> bool {
        !self.rolled_back
            && matches!(self.status, EffectStatus::Completed)
            && self.rollback_data.is_some()
    }
}

/// Effect 执行结果
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EffectResult {
    /// Effect ID
    pub effect_id: String,
    /// 是否成功
    pub success: bool,
    /// 结果消息
    pub message: String,
    /// 返回数据
    pub data: Option<serde_json::Value>,
    /// 创建的资源 ID（如果是创建操作）
    pub created_id: Option<String>,
}

/// 审计日志条目
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditLogEntry {
    /// 日志 ID
    pub id: String,
    /// Trace ID
    pub trace_id: String,
    /// Session ID
    pub session_id: String,
    /// Effect ID
    pub effect_id: String,
    /// 操作类型
    pub operation: EffectOperation,
    /// 资源类型
    pub resource_type: String,
    /// 资源 ID
    pub resource_id: Option<String>,
    /// 操作数据摘要（脱敏后）
    pub data_summary: String,
    /// 执行状态
    pub status: EffectStatus,
    /// 来源
    pub source: String,
    /// 用户是否确认
    pub user_confirmed: bool,
    /// 是否已回滚
    pub rolled_back: bool,
    /// 时间戳
    pub timestamp: i64,
}

impl From<&Effect> for AuditLogEntry {
    fn from(effect: &Effect) -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            trace_id: effect.trace_id.clone(),
            session_id: effect.session_id.clone(),
            effect_id: effect.id.clone(),
            operation: effect.operation,
            resource_type: effect.resource_type.clone(),
            resource_id: effect.resource_id.clone(),
            data_summary: Self::redact_data(&effect.data),
            status: effect.status,
            source: effect.source.clone(),
            user_confirmed: effect.user_confirmed,
            rolled_back: effect.rolled_back,
            timestamp: chrono::Utc::now().timestamp_millis(),
        }
    }
}

impl AuditLogEntry {
    /// 脱敏数据
    fn redact_data(data: &serde_json::Value) -> String {
        // 简单实现：只保留键名和类型
        match data {
            serde_json::Value::Object(map) => {
                let keys: Vec<&str> = map.keys().map(|k| k.as_str()).collect();
                format!("{{{}...}}", keys.join(", "))
            }
            _ => format!("{:?}", data.to_string().chars().take(50).collect::<String>()),
        }
    }
}

/// 回滚结果
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RollbackResult {
    /// 回滚的 Effects
    pub items: Vec<RollbackItemResult>,
}

/// 单个回滚项结果
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RollbackItemResult {
    pub effect_id: String,
    pub success: bool,
    pub message: String,
}

impl RollbackItemResult {
    pub fn success(effect: &Effect) -> Self {
        Self {
            effect_id: effect.id.clone(),
            success: true,
            message: "回滚成功".to_string(),
        }
    }

    pub fn failed(effect: &Effect, error: impl ToString) -> Self {
        Self {
            effect_id: effect.id.clone(),
            success: false,
            message: error.to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_effect_creation() {
        let effect = Effect::new(
            "plan_1",
            "trace_1",
            "session_1",
            EffectOperation::Create,
            "task",
            serde_json::json!({"title": "Test"}),
        );

        assert_eq!(effect.operation, EffectOperation::Create);
        assert_eq!(effect.status, EffectStatus::Pending);
        assert!(!effect.requires_confirmation);
    }

    #[test]
    fn test_effect_confirmation() {
        let mut effect = Effect::new(
            "plan_1",
            "trace_1",
            "session_1",
            EffectOperation::Create,
            "task",
            serde_json::json!({"title": "Test"}),
        )
        .with_confirmation_required();

        assert_eq!(effect.status, EffectStatus::AwaitingConfirm);
        assert!(!effect.can_execute());

        effect.confirm();
        assert!(effect.user_confirmed);
        assert!(effect.can_execute());
    }

    #[test]
    fn test_effect_lifecycle() {
        let mut effect = Effect::new(
            "plan_1",
            "trace_1",
            "session_1",
            EffectOperation::Update,
            "task",
            serde_json::json!({"status": "completed"}),
        )
        .with_resource_id("task_123");

        // 执行
        effect.mark_executing();
        assert_eq!(effect.status, EffectStatus::Executing);

        // 完成
        effect.set_rollback_data(serde_json::json!({"status": "active"}));
        effect.mark_completed();
        assert_eq!(effect.status, EffectStatus::Completed);
        assert!(effect.can_rollback());

        // 回滚
        effect.mark_rolled_back();
        assert_eq!(effect.status, EffectStatus::RolledBack);
        assert!(!effect.can_rollback());
    }
}


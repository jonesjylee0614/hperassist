//! Trace 上下文与审计系统
//!
//! 提供请求追踪和审计日志功能

use serde::{Deserialize, Serialize};
use std::collections::HashSet;

use super::types::{RiskLevel, SkillMatch};

/// Trace 上下文（贯穿整个请求）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TraceContext {
    /// Trace ID
    pub trace_id: String,

    /// 父 Span ID（如果是子调用）
    pub parent_span_id: Option<String>,

    /// 当前 Span ID
    pub span_id: String,

    /// 开始时间
    pub start_time: i64,

    /// 事件列表
    pub events: Vec<TraceEvent>,

    /// 附加属性
    pub attributes: serde_json::Value,
}

impl TraceContext {
    /// 创建新的 Trace 上下文
    pub fn new() -> Self {
        let trace_id = uuid::Uuid::new_v4().to_string();
        Self {
            trace_id: trace_id.clone(),
            parent_span_id: None,
            span_id: trace_id,
            start_time: chrono::Utc::now().timestamp_millis(),
            events: Vec::new(),
            attributes: serde_json::json!({}),
        }
    }

    /// 创建子 Span
    pub fn child_span(&self) -> Self {
        Self {
            trace_id: self.trace_id.clone(),
            parent_span_id: Some(self.span_id.clone()),
            span_id: uuid::Uuid::new_v4().to_string(),
            start_time: chrono::Utc::now().timestamp_millis(),
            events: Vec::new(),
            attributes: serde_json::json!({}),
        }
    }

    /// 添加事件
    pub fn add_event(&mut self, event: TraceEvent) {
        self.events.push(event);
    }

    /// 记录简单事件
    pub fn log(&mut self, event_type: impl Into<String>, details: serde_json::Value) {
        self.events.push(TraceEvent::new(event_type, details));
    }

    /// 设置属性
    pub fn set_attribute(&mut self, key: &str, value: serde_json::Value) {
        if let Some(obj) = self.attributes.as_object_mut() {
            obj.insert(key.to_string(), value);
        }
    }

    /// 获取持续时间（毫秒）
    pub fn duration_ms(&self) -> u64 {
        let now = chrono::Utc::now().timestamp_millis();
        (now - self.start_time) as u64
    }
}

impl Default for TraceContext {
    fn default() -> Self {
        Self::new()
    }
}

/// Trace 事件
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TraceEvent {
    /// 时间戳
    pub timestamp: i64,

    /// 事件类型
    pub event_type: String,

    /// 详情
    pub details: serde_json::Value,
}

impl TraceEvent {
    pub fn new(event_type: impl Into<String>, details: serde_json::Value) -> Self {
        Self {
            timestamp: chrono::Utc::now().timestamp_millis(),
            event_type: event_type.into(),
            details,
        }
    }
}

/// 审计日志（持久化）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditLog {
    pub id: String,
    pub trace_id: String,
    pub timestamp: i64,

    /// 用户输入摘要（脱敏）
    pub input_summary: String,

    /// 候选 Skills
    pub candidates: Vec<String>,

    /// 最终选择的 Skill
    pub selected_skill: String,

    /// 参数（脱敏）
    pub arguments_redacted: serde_json::Value,

    /// 风险等级
    pub risk_level: RiskLevel,

    /// 是否确认
    pub confirmed: Option<bool>,

    /// 执行结果
    pub result_status: String,

    /// 副作用
    pub side_effects: Vec<String>,
}

impl AuditLog {
    /// 从 SkillMatch 创建审计日志
    pub fn from_skill_match(
        skill_match: &SkillMatch,
        result_status: &str,
        risk_level: RiskLevel,
    ) -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            trace_id: skill_match.trace_id.clone(),
            timestamp: chrono::Utc::now().timestamp_millis(),
            input_summary: truncate_string(&skill_match.reasoning, 200),
            candidates: skill_match.candidates.iter().map(|c| c.skill_id.clone()).collect(),
            selected_skill: skill_match.skill_id.clone(),
            arguments_redacted: skill_match.arguments.clone(), // 应该由调用方脱敏
            risk_level,
            confirmed: if skill_match.requires_confirmation {
                Some(true)
            } else {
                None
            },
            result_status: result_status.to_string(),
            side_effects: Vec::new(),
        }
    }
}

/// 脱敏策略 trait
pub trait RedactionStrategy: Send + Sync {
    /// 脱敏值
    fn redact(&self, value: &serde_json::Value, skill_id: &str) -> serde_json::Value;

    /// 脱敏字符串
    fn redact_string(&self, value: &str) -> String;
}

/// 默认脱敏策略
pub struct DefaultRedactionStrategy {
    /// 敏感字段列表
    sensitive_fields: HashSet<String>,
    /// 最大字符串长度
    max_string_length: usize,
}

impl DefaultRedactionStrategy {
    pub fn new() -> Self {
        let mut sensitive_fields = HashSet::new();
        for field in &[
            "password",
            "token",
            "key",
            "secret",
            "credential",
            "api_key",
            "auth",
            "authorization",
            "private",
            "ssn",
            "credit_card",
        ] {
            sensitive_fields.insert(field.to_string());
        }

        Self {
            sensitive_fields,
            max_string_length: 500,
        }
    }

    pub fn with_sensitive_fields(mut self, fields: Vec<String>) -> Self {
        for field in fields {
            self.sensitive_fields.insert(field.to_lowercase());
        }
        self
    }

    fn is_sensitive_field(&self, field: &str) -> bool {
        let lower = field.to_lowercase();
        self.sensitive_fields.iter().any(|s| lower.contains(s))
    }

    fn redact_value_recursive(&self, value: &serde_json::Value, path: &str) -> serde_json::Value {
        match value {
            serde_json::Value::Object(obj) => {
                let mut redacted = serde_json::Map::new();
                for (key, val) in obj {
                    let new_path = if path.is_empty() {
                        key.clone()
                    } else {
                        format!("{}.{}", path, key)
                    };

                    if self.is_sensitive_field(key) {
                        redacted.insert(key.clone(), serde_json::Value::String("[REDACTED]".to_string()));
                    } else {
                        redacted.insert(key.clone(), self.redact_value_recursive(val, &new_path));
                    }
                }
                serde_json::Value::Object(redacted)
            }
            serde_json::Value::Array(arr) => {
                serde_json::Value::Array(
                    arr.iter()
                        .enumerate()
                        .map(|(i, v)| {
                            let new_path = format!("{}[{}]", path, i);
                            self.redact_value_recursive(v, &new_path)
                        })
                        .collect(),
                )
            }
            serde_json::Value::String(s) => {
                if s.len() > self.max_string_length {
                    serde_json::Value::String(format!(
                        "{}... [truncated {} chars]",
                        &s[..self.max_string_length],
                        s.len() - self.max_string_length
                    ))
                } else {
                    value.clone()
                }
            }
            _ => value.clone(),
        }
    }
}

impl Default for DefaultRedactionStrategy {
    fn default() -> Self {
        Self::new()
    }
}

impl RedactionStrategy for DefaultRedactionStrategy {
    fn redact(&self, value: &serde_json::Value, _skill_id: &str) -> serde_json::Value {
        self.redact_value_recursive(value, "")
    }

    fn redact_string(&self, value: &str) -> String {
        if value.len() > self.max_string_length {
            format!(
                "{}... [truncated {} chars]",
                &value[..self.max_string_length],
                value.len() - self.max_string_length
            )
        } else {
            value.to_string()
        }
    }
}

/// Skill 特定的脱敏策略
pub struct SkillSpecificRedactionStrategy {
    base: DefaultRedactionStrategy,
    /// Skill ID -> 额外敏感字段
    skill_sensitive_fields: std::collections::HashMap<String, HashSet<String>>,
}

impl SkillSpecificRedactionStrategy {
    pub fn new() -> Self {
        Self {
            base: DefaultRedactionStrategy::new(),
            skill_sensitive_fields: std::collections::HashMap::new(),
        }
    }

    pub fn add_skill_sensitive_field(&mut self, skill_id: &str, field: &str) {
        self.skill_sensitive_fields
            .entry(skill_id.to_string())
            .or_default()
            .insert(field.to_lowercase());
    }
}

impl Default for SkillSpecificRedactionStrategy {
    fn default() -> Self {
        Self::new()
    }
}

impl RedactionStrategy for SkillSpecificRedactionStrategy {
    fn redact(&self, value: &serde_json::Value, skill_id: &str) -> serde_json::Value {
        // 先用基础策略
        let mut redacted = self.base.redact(value, skill_id);

        // 再应用 Skill 特定的脱敏
        if let Some(extra_fields) = self.skill_sensitive_fields.get(skill_id) {
            redacted = redact_extra_fields(&redacted, extra_fields);
        }

        redacted
    }

    fn redact_string(&self, value: &str) -> String {
        self.base.redact_string(value)
    }
}

fn redact_extra_fields(value: &serde_json::Value, fields: &HashSet<String>) -> serde_json::Value {
    match value {
        serde_json::Value::Object(obj) => {
            let mut redacted = serde_json::Map::new();
            for (key, val) in obj {
                if fields.contains(&key.to_lowercase()) {
                    redacted.insert(key.clone(), serde_json::Value::String("[REDACTED]".to_string()));
                } else {
                    redacted.insert(key.clone(), redact_extra_fields(val, fields));
                }
            }
            serde_json::Value::Object(redacted)
        }
        serde_json::Value::Array(arr) => {
            serde_json::Value::Array(arr.iter().map(|v| redact_extra_fields(v, fields)).collect())
        }
        _ => value.clone(),
    }
}

/// 截断字符串
fn truncate_string(s: &str, max_len: usize) -> String {
    if s.len() <= max_len {
        s.to_string()
    } else {
        format!("{}...", &s[..max_len.saturating_sub(3)])
    }
}

// ============================================================================
// 测试
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_trace_context_creation() {
        let ctx = TraceContext::new();
        assert!(!ctx.trace_id.is_empty());
        assert_eq!(ctx.span_id, ctx.trace_id);
        assert!(ctx.parent_span_id.is_none());
    }

    #[test]
    fn test_child_span() {
        let parent = TraceContext::new();
        let child = parent.child_span();

        assert_eq!(child.trace_id, parent.trace_id);
        assert_eq!(child.parent_span_id, Some(parent.span_id.clone()));
        assert_ne!(child.span_id, parent.span_id);
    }

    #[test]
    fn test_add_event() {
        let mut ctx = TraceContext::new();
        ctx.log("test_event", serde_json::json!({"key": "value"}));

        assert_eq!(ctx.events.len(), 1);
        assert_eq!(ctx.events[0].event_type, "test_event");
    }

    #[test]
    fn test_default_redaction() {
        let strategy = DefaultRedactionStrategy::new();
        let value = serde_json::json!({
            "username": "test",
            "password": "secret",
            "data": {
                "api_key": "key123",
                "normal": "value"
            }
        });

        let redacted = strategy.redact(&value, "test.skill");

        assert_eq!(redacted["username"], "test");
        assert_eq!(redacted["password"], "[REDACTED]");
        assert_eq!(redacted["data"]["api_key"], "[REDACTED]");
        assert_eq!(redacted["data"]["normal"], "value");
    }

    #[test]
    fn test_string_truncation() {
        let strategy = DefaultRedactionStrategy::new();
        let long_string = "a".repeat(1000);

        let redacted = strategy.redact_string(&long_string);
        assert!(redacted.len() < 1000);
        assert!(redacted.contains("[truncated"));
    }

    #[test]
    fn test_skill_specific_redaction() {
        let mut strategy = SkillSpecificRedactionStrategy::new();
        strategy.add_skill_sensitive_field("test.skill", "custom_field");

        let value = serde_json::json!({
            "normal": "value",
            "custom_field": "sensitive"
        });

        let redacted = strategy.redact(&value, "test.skill");
        assert_eq!(redacted["normal"], "value");
        assert_eq!(redacted["custom_field"], "[REDACTED]");

        // 其他 Skill 不受影响
        let redacted2 = strategy.redact(&value, "other.skill");
        assert_eq!(redacted2["custom_field"], "sensitive");
    }

    #[test]
    fn test_truncate_string() {
        assert_eq!(truncate_string("short", 10), "short");
        assert_eq!(truncate_string("this is a long string", 10), "this is...");
    }
}


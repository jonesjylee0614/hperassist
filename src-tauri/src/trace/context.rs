//! Trace 上下文

use std::collections::HashMap;
use serde::{Deserialize, Serialize};

/// Trace 事件类型
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TraceEventType {
    /// 用户输入
    UserInput,
    /// 意图分类
    IntentClassified,
    /// FSM 状态转换
    FsmTransition,
    /// 澄清发送
    ClarificationSent,
    /// 用户澄清回复
    UserClarified,
    /// 计划生成
    PlanGenerated,
    /// Effect 执行
    EffectExecuted,
    /// Effect 回滚
    EffectRolledBack,
    /// 响应发送
    ResponseSent,
    /// 错误
    Error,
    /// 自定义
    Custom(String),
}

/// Trace 事件
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TraceEvent {
    /// 事件 ID
    pub event_id: String,
    /// 事件类型
    pub event_type: TraceEventType,
    /// 时间戳（毫秒）
    pub timestamp: i64,
    /// 事件数据
    pub data: HashMap<String, serde_json::Value>,
    /// 耗时（毫秒，可选）
    pub duration_ms: Option<u64>,
}

impl TraceEvent {
    pub fn new(event_type: TraceEventType) -> Self {
        Self {
            event_id: uuid::Uuid::new_v4().to_string(),
            event_type,
            timestamp: chrono::Utc::now().timestamp_millis(),
            data: HashMap::new(),
            duration_ms: None,
        }
    }

    pub fn with_data(mut self, key: &str, value: serde_json::Value) -> Self {
        self.data.insert(key.to_string(), value);
        self
    }

    pub fn with_duration(mut self, duration_ms: u64) -> Self {
        self.duration_ms = Some(duration_ms);
        self
    }
}

/// Trace 上下文
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TraceContext {
    /// Trace ID
    pub trace_id: String,
    /// Session ID
    pub session_id: String,
    /// 父 Span ID（如果是子调用）
    pub parent_span_id: Option<String>,
    /// 当前 Span ID
    pub span_id: String,
    /// 开始时间
    pub start_time: i64,
    /// 结束时间
    pub end_time: Option<i64>,
    /// 事件列表
    pub events: Vec<TraceEvent>,
    /// 元数据
    pub metadata: HashMap<String, serde_json::Value>,
}

impl TraceContext {
    /// 创建新的 Trace 上下文
    pub fn new(session_id: &str) -> Self {
        Self {
            trace_id: uuid::Uuid::new_v4().to_string(),
            session_id: session_id.to_string(),
            parent_span_id: None,
            span_id: uuid::Uuid::new_v4().to_string(),
            start_time: chrono::Utc::now().timestamp_millis(),
            end_time: None,
            events: Vec::new(),
            metadata: HashMap::new(),
        }
    }

    /// 创建子 Span
    pub fn child_span(&self) -> Self {
        Self {
            trace_id: self.trace_id.clone(),
            session_id: self.session_id.clone(),
            parent_span_id: Some(self.span_id.clone()),
            span_id: uuid::Uuid::new_v4().to_string(),
            start_time: chrono::Utc::now().timestamp_millis(),
            end_time: None,
            events: Vec::new(),
            metadata: HashMap::new(),
        }
    }

    /// 添加事件
    pub fn add_event(&mut self, event: TraceEvent) {
        self.events.push(event);
    }

    /// 记录用户输入
    pub fn record_user_input(&mut self, input: &str) {
        let event = TraceEvent::new(TraceEventType::UserInput)
            .with_data("input", serde_json::Value::String(input.to_string()));
        self.add_event(event);
    }

    /// 记录意图分类
    pub fn record_intent_classified(
        &mut self,
        domain: &str,
        action: &str,
        confidence: f32,
        needs_disambiguation: bool,
        duration_ms: u64,
    ) {
        let event = TraceEvent::new(TraceEventType::IntentClassified)
            .with_data("domain", serde_json::Value::String(domain.to_string()))
            .with_data("action", serde_json::Value::String(action.to_string()))
            .with_data("confidence", serde_json::json!(confidence))
            .with_data("needs_disambiguation", serde_json::json!(needs_disambiguation))
            .with_duration(duration_ms);
        self.add_event(event);
    }

    /// 记录 FSM 状态转换
    pub fn record_fsm_transition(&mut self, from: &str, to: &str, guard: Option<&str>) {
        let mut event = TraceEvent::new(TraceEventType::FsmTransition)
            .with_data("from", serde_json::Value::String(from.to_string()))
            .with_data("to", serde_json::Value::String(to.to_string()));
        
        if let Some(g) = guard {
            event = event.with_data("guard", serde_json::Value::String(g.to_string()));
        }
        
        self.add_event(event);
    }

    /// 记录澄清发送
    pub fn record_clarification_sent(&mut self, question: &str, options: &[String]) {
        let event = TraceEvent::new(TraceEventType::ClarificationSent)
            .with_data("question", serde_json::Value::String(question.to_string()))
            .with_data("options", serde_json::json!(options));
        self.add_event(event);
    }

    /// 记录 Effect 执行
    pub fn record_effect_executed(
        &mut self,
        effect_id: &str,
        operation: &str,
        resource_type: &str,
        success: bool,
    ) {
        let event = TraceEvent::new(TraceEventType::EffectExecuted)
            .with_data("effect_id", serde_json::Value::String(effect_id.to_string()))
            .with_data("operation", serde_json::Value::String(operation.to_string()))
            .with_data("resource_type", serde_json::Value::String(resource_type.to_string()))
            .with_data("success", serde_json::json!(success));
        self.add_event(event);
    }

    /// 记录错误
    pub fn record_error(&mut self, error: &str, context: Option<&str>) {
        let mut event = TraceEvent::new(TraceEventType::Error)
            .with_data("error", serde_json::Value::String(error.to_string()));
        
        if let Some(ctx) = context {
            event = event.with_data("context", serde_json::Value::String(ctx.to_string()));
        }
        
        self.add_event(event);
    }

    /// 添加元数据
    pub fn add_metadata(&mut self, key: &str, value: serde_json::Value) {
        self.metadata.insert(key.to_string(), value);
    }

    /// 结束 Trace
    pub fn finish(&mut self) {
        self.end_time = Some(chrono::Utc::now().timestamp_millis());
    }

    /// 获取持续时间
    pub fn duration_ms(&self) -> Option<i64> {
        self.end_time.map(|end| end - self.start_time)
    }

    /// 转换为 JSON 日志格式
    pub fn to_log_json(&self) -> serde_json::Value {
        serde_json::json!({
            "trace_id": self.trace_id,
            "session_id": self.session_id,
            "span_id": self.span_id,
            "parent_span_id": self.parent_span_id,
            "start_time": self.start_time,
            "end_time": self.end_time,
            "duration_ms": self.duration_ms(),
            "events": self.events,
            "metadata": self.metadata,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_trace_context_creation() {
        let ctx = TraceContext::new("session_1");
        
        assert!(!ctx.trace_id.is_empty());
        assert_eq!(ctx.session_id, "session_1");
        assert!(ctx.events.is_empty());
    }

    #[test]
    fn test_add_events() {
        let mut ctx = TraceContext::new("session_1");
        
        ctx.record_user_input("一会跑步");
        ctx.record_intent_classified("task", "create", 0.65, true, 150);
        ctx.record_fsm_transition("Idle", "IntentClassify", None);

        assert_eq!(ctx.events.len(), 3);
    }

    #[test]
    fn test_child_span() {
        let parent = TraceContext::new("session_1");
        let child = parent.child_span();

        assert_eq!(child.trace_id, parent.trace_id);
        assert_eq!(child.parent_span_id, Some(parent.span_id.clone()));
        assert_ne!(child.span_id, parent.span_id);
    }

    #[test]
    fn test_finish() {
        let mut ctx = TraceContext::new("session_1");
        assert!(ctx.end_time.is_none());
        
        ctx.finish();
        assert!(ctx.end_time.is_some());
        assert!(ctx.duration_ms().unwrap() >= 0);
    }
}


//! FSM 相关的 HTTP API 路由
//! 
//! 提供对话状态机、意图识别、澄清等功能的 API 端点

use axum::{
    extract::State,
    http::StatusCode,
    response::IntoResponse,
    Json,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

use crate::http_api::ApiState;
use crate::conversation::{IntentV2, OrchestratorResponse, ConversationState};

// ============================================================================
// 请求/响应类型
// ============================================================================

/// 意图分类请求
#[derive(Debug, Deserialize)]
pub struct ClassifyIntentRequest {
    pub session_id: String,
    pub input: String,
    /// 会话上下文（可选）
    pub context: Option<ConversationContext>,
}

/// 会话上下文
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ConversationContext {
    /// 最近的消息历史
    pub recent_messages: Vec<String>,
    /// 当前活动的 Flow ID
    pub active_flow_id: Option<String>,
    /// 上一次意图
    pub last_intent: Option<String>,
}

/// 意图分类结果
#[derive(Debug, Clone, Serialize)]
pub struct ClassifyResult {
    pub domain: String,
    pub action: String,
    pub object: Option<String>,
    pub slots: std::collections::HashMap<String, serde_json::Value>,
    pub confidence: f32,
    pub needs_disambiguation: bool,
    pub disambiguation_reasons: Vec<String>,
    pub raw_llm_response: Option<String>,
}

/// 意图分类响应
#[derive(Debug, Serialize)]
pub struct ClassifyIntentResponse {
    pub success: bool,
    pub result: Option<ClassifyResult>,
    pub needs_disambiguation: bool,
    pub clarification: Option<ClarificationInfo>,
    pub trace_id: Option<String>,
    pub error: Option<String>,
}

/// 澄清信息
#[derive(Debug, Serialize)]
pub struct ClarificationInfo {
    pub question: String,
    pub options: Vec<String>,
    pub default_option: Option<usize>,
    pub clarification_type: String,
}

/// 执行意图请求
#[derive(Debug, Deserialize)]
pub struct ExecuteIntentRequest {
    pub session_id: String,
    pub intent: IntentPayload,
    /// 是否已确认（用于高风险操作）
    pub confirmed: bool,
}

/// 意图载荷
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct IntentPayload {
    pub domain: String,
    pub action: String,
    pub object: Option<String>,
    pub slots: std::collections::HashMap<String, serde_json::Value>,
    pub confidence: f32,
}

/// 执行响应
#[derive(Debug, Serialize)]
pub struct ExecuteIntentResponse {
    pub success: bool,
    pub requires_confirmation: bool,
    pub confirmation: Option<ConfirmationInfo>,
    pub result: Option<ExecutionResultInfo>,
    pub error: Option<String>,
}

/// 确认信息
#[derive(Debug, Serialize)]
pub struct ConfirmationInfo {
    pub risk_level: String,
    pub message: String,
    pub changes_summary: Vec<String>,
}

/// 执行结果信息
#[derive(Debug, Serialize)]
pub struct ExecutionResultInfo {
    pub effect_ids: Vec<String>,
    pub message: String,
    pub data: Option<serde_json::Value>,
}

/// 澄清回复请求
#[derive(Debug, Deserialize)]
pub struct ClarifyRequest {
    pub session_id: String,
    pub clarification_id: String,
    pub response: String,
    /// 选择的选项索引（如果适用）
    pub selected_option: Option<usize>,
}

/// 澄清回复响应
#[derive(Debug, Serialize)]
pub struct ClarifyResponse {
    pub success: bool,
    pub resolved_intent: Option<IntentPayload>,
    pub needs_more_info: bool,
    pub next_clarification: Option<ClarificationInfo>,
    pub error: Option<String>,
}

/// Flow 状态请求
#[derive(Debug, Deserialize)]
pub struct FlowStateRequest {
    pub session_id: String,
    pub action: FlowAction,
}

/// Flow 动作
#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FlowAction {
    /// 获取当前状态
    GetCurrent,
    /// 取消当前 Flow
    Cancel,
    /// 后退一步
    StepBack,
    /// 提交槽位值
    SubmitSlot { slot_name: String, value: serde_json::Value },
}

/// Flow 状态响应
#[derive(Debug, Serialize)]
pub struct FlowStateResponse {
    pub success: bool,
    pub flow: Option<FlowInfo>,
    pub error: Option<String>,
}

/// Flow 信息
#[derive(Debug, Serialize)]
pub struct FlowInfo {
    pub flow_id: String,
    pub flow_type: String,
    pub current_step: usize,
    pub total_steps: usize,
    pub collected_slots: std::collections::HashMap<String, serde_json::Value>,
    pub missing_slots: Vec<String>,
    pub expires_at: Option<i64>,
}

/// Trace 查询请求
#[derive(Debug, Deserialize)]
pub struct TraceQueryRequest {
    pub session_id: Option<String>,
    pub trace_id: Option<String>,
    pub start_time: Option<i64>,
    pub end_time: Option<i64>,
    pub limit: Option<usize>,
}

/// Trace 响应
#[derive(Debug, Serialize)]
pub struct TraceResponse {
    pub success: bool,
    pub traces: Vec<TraceSummaryInfo>,
    pub detail: Option<serde_json::Value>,
    pub error: Option<String>,
}

/// Trace 摘要信息
#[derive(Debug, Serialize)]
pub struct TraceSummaryInfo {
    pub trace_id: String,
    pub session_id: String,
    pub start_time: i64,
    pub end_time: Option<i64>,
    pub duration_ms: Option<i64>,
    pub event_count: usize,
}

// ============================================================================
// 路由处理器
// ============================================================================

/// 意图分类
pub async fn classify_intent(
    State(state): State<Arc<ApiState>>,
    Json(req): Json<ClassifyIntentRequest>,
) -> impl IntoResponse {
    // 使用 Orchestrator 处理输入
    match state.orchestrator.process(&req.session_id, &req.input).await {
        Ok(response) => {
            // 根据 OrchestratorResponse 类型返回相应结果
            match response {
                OrchestratorResponse::Clarification { request } => {
                    (StatusCode::OK, Json(ClassifyIntentResponse {
                        success: true,
                        result: None,
                        needs_disambiguation: true,
                        clarification: Some(ClarificationInfo {
                            question: request.question,
                            options: request.options.iter().map(|o| o.label.clone()).collect(),
                            default_option: request.options.iter().position(|o| o.is_default),
                            clarification_type: "intent".to_string(),
                        }),
                        trace_id: Some(uuid::Uuid::new_v4().to_string()),
                        error: None,
                    }))
                }
                OrchestratorResponse::ExecutionResult { success, message, effects } => {
                    (StatusCode::OK, Json(ClassifyIntentResponse {
                        success,
                        result: Some(ClassifyResult {
                            domain: "task".to_string(),
                            action: "execute".to_string(),
                            object: None,
                            slots: std::collections::HashMap::new(),
                            confidence: 0.95,
                            needs_disambiguation: false,
                            disambiguation_reasons: vec![],
                            raw_llm_response: Some(message),
                        }),
                        needs_disambiguation: false,
                        clarification: None,
                        trace_id: Some(uuid::Uuid::new_v4().to_string()),
                        error: None,
                    }))
                }
                OrchestratorResponse::Chat { message } => {
                    (StatusCode::OK, Json(ClassifyIntentResponse {
                        success: true,
                        result: Some(ClassifyResult {
                            domain: "chat".to_string(),
                            action: "respond".to_string(),
                            object: None,
                            slots: std::collections::HashMap::new(),
                            confidence: 0.9,
                            needs_disambiguation: false,
                            disambiguation_reasons: vec![],
                            raw_llm_response: Some(message),
                        }),
                        needs_disambiguation: false,
                        clarification: None,
                        trace_id: Some(uuid::Uuid::new_v4().to_string()),
                        error: None,
                    }))
                }
                OrchestratorResponse::ConfirmationRequired { confirmation, pending_effects } => {
                    (StatusCode::OK, Json(ClassifyIntentResponse {
                        success: true,
                        result: None,
                        needs_disambiguation: true,
                        clarification: Some(ClarificationInfo {
                            question: "需要确认执行".to_string(),
                            options: vec!["确认".to_string(), "取消".to_string()],
                            default_option: Some(0),
                            clarification_type: "confirmation".to_string(),
                        }),
                        trace_id: Some(uuid::Uuid::new_v4().to_string()),
                        error: None,
                    }))
                }
                OrchestratorResponse::Cancelled { message } => {
                    (StatusCode::OK, Json(ClassifyIntentResponse {
                        success: true,
                        result: Some(ClassifyResult {
                            domain: "system".to_string(),
                            action: "cancel".to_string(),
                            object: None,
                            slots: std::collections::HashMap::new(),
                            confidence: 1.0,
                            needs_disambiguation: false,
                            disambiguation_reasons: vec![],
                            raw_llm_response: Some(message),
                        }),
                        needs_disambiguation: false,
                        clarification: None,
                        trace_id: Some(uuid::Uuid::new_v4().to_string()),
                        error: None,
                    }))
                }
                OrchestratorResponse::PlanError { errors } => {
                    (StatusCode::OK, Json(ClassifyIntentResponse {
                        success: false,
                        result: None,
                        needs_disambiguation: false,
                        clarification: None,
                        trace_id: Some(uuid::Uuid::new_v4().to_string()),
                        error: Some(errors.join("; ")),
                    }))
                }
            }
        }
        Err(e) => {
            (StatusCode::INTERNAL_SERVER_ERROR, Json(ClassifyIntentResponse {
                success: false,
                result: None,
                needs_disambiguation: false,
                clarification: None,
                trace_id: None,
                error: Some(e.to_string()),
            }))
        }
    }
}

/// 执行意图
pub async fn execute_intent(
    State(state): State<Arc<ApiState>>,
    Json(req): Json<ExecuteIntentRequest>,
) -> impl IntoResponse {
    // TODO: 完整实现
    // 1. 检查风险级别，必要时要求确认
    // 2. 生成执行计划
    // 3. 通过 Effects 层执行
    // 4. 记录 Trace
    
    let response = ExecuteIntentResponse {
        success: true,
        requires_confirmation: false,
        confirmation: None,
        result: Some(ExecutionResultInfo {
            effect_ids: vec![uuid::Uuid::new_v4().to_string()],
            message: "操作已执行".to_string(),
            data: None,
        }),
        error: None,
    };

    (StatusCode::OK, Json(response))
}

/// 处理澄清回复
pub async fn handle_clarification(
    State(state): State<Arc<ApiState>>,
    Json(req): Json<ClarifyRequest>,
) -> impl IntoResponse {
    // TODO: 完整实现
    // 1. 解析用户的澄清回复
    // 2. 更新 FlowState 槽位
    // 3. 检查是否需要更多信息
    // 4. 返回解析后的意图或下一个澄清问题
    
    let response = ClarifyResponse {
        success: true,
        resolved_intent: Some(IntentPayload {
            domain: "task".to_string(),
            action: "create".to_string(),
            object: Some("task_item".to_string()),
            slots: std::collections::HashMap::new(),
            confidence: 0.95,
        }),
        needs_more_info: false,
        next_clarification: None,
        error: None,
    };

    (StatusCode::OK, Json(response))
}

/// 管理 Flow 状态
pub async fn manage_flow(
    State(state): State<Arc<ApiState>>,
    Json(req): Json<FlowStateRequest>,
) -> impl IntoResponse {
    // TODO: 完整实现
    // 根据 action 类型处理：
    // - GetCurrent: 返回当前 Flow 状态
    // - Cancel: 取消当前 Flow
    // - StepBack: 回退一步
    // - SubmitSlot: 提交槽位值
    
    let response = FlowStateResponse {
        success: true,
        flow: None,
        error: None,
    };

    (StatusCode::OK, Json(response))
}

/// 查询 Trace
pub async fn query_traces(
    State(state): State<Arc<ApiState>>,
    Json(req): Json<TraceQueryRequest>,
) -> impl IntoResponse {
    // TODO: 完整实现
    // 1. 根据查询条件检索 Traces
    // 2. 如果指定了 trace_id，返回详情
    // 3. 否则返回摘要列表
    
    let response = TraceResponse {
        success: true,
        traces: vec![],
        detail: None,
        error: None,
    };

    (StatusCode::OK, Json(response))
}

/// FSM 状态查询
#[derive(Debug, Serialize)]
pub struct FsmStateResponse {
    pub success: bool,
    pub session_id: String,
    pub current_state: String,
    pub mode: String,
    pub active_flow: Option<FlowInfo>,
    pub last_intent: Option<IntentPayload>,
}

pub async fn get_fsm_state(
    State(state): State<Arc<ApiState>>,
    axum::extract::Path(session_id): axum::extract::Path<String>,
) -> impl IntoResponse {
    // 从 Orchestrator 获取实际状态
    let current_state = state.orchestrator.get_fsm_state(&session_id).await
        .map(|s| format!("{:?}", s))
        .unwrap_or_else(|| "Idle".to_string());

    let response = FsmStateResponse {
        success: true,
        session_id,
        current_state,
        mode: "chat".to_string(),
        active_flow: None,
        last_intent: None,
    };

    (StatusCode::OK, Json(response))
}

// ============================================================================
// 路由注册
// ============================================================================

/// 注册 FSM 相关路由
pub fn fsm_routes() -> axum::Router<Arc<ApiState>> {
    use axum::routing::{get, post};

    axum::Router::new()
        // 意图相关
        .route("/intent/classify", post(classify_intent))
        .route("/intent/execute", post(execute_intent))
        
        // 澄清相关
        .route("/clarify", post(handle_clarification))
        
        // Flow 相关
        .route("/flow", post(manage_flow))
        
        // FSM 状态
        .route("/fsm/:session_id", get(get_fsm_state))
        
        // Trace 相关
        .route("/traces", post(query_traces))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_intent_payload_serialization() {
        let payload = IntentPayload {
            domain: "task".to_string(),
            action: "create".to_string(),
            object: Some("task_item".to_string()),
            slots: std::collections::HashMap::new(),
            confidence: 0.85,
        };

        let json = serde_json::to_string(&payload).unwrap();
        assert!(json.contains("task"));
        assert!(json.contains("create"));
    }

    #[test]
    fn test_clarification_info_serialization() {
        let info = ClarificationInfo {
            question: "要创建任务还是仅记录?".to_string(),
            options: vec!["创建任务".to_string(), "仅记录".to_string()],
            default_option: Some(0),
            clarification_type: "intent_type".to_string(),
        };

        let json = serde_json::to_string(&info).unwrap();
        assert!(json.contains("要创建任务"));
    }
}


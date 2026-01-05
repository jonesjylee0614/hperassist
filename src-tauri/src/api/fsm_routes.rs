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
// OrchestratorResponse not needed after P0-2 refactor - classify_intent now uses ClassifyOnlyResult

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

/// 意图分类（P0-2 修复：纯读操作，零副作用）
///
/// 此 API 仅分类意图，不触发任何写操作。
/// 如需执行，请使用 execute_intent API。
pub async fn classify_intent(
    State(state): State<Arc<ApiState>>,
    Json(req): Json<ClassifyIntentRequest>,
) -> impl IntoResponse {
    use crate::conversation::ClassifyOnlyResult;

    let trace_id = uuid::Uuid::new_v4().to_string();

    // P0-2: 使用 classify_only 替代 process，确保纯读操作
    match state.orchestrator.classify_only(&req.session_id, &req.input).await {
        Ok(result) => {
            match result {
                ClassifyOnlyResult::Ready { intent, risk_level: _, requires_confirmation, effect_summary } => {
                    // 意图已就绪，可以执行
                    let domain = format!("{:?}", intent.domain).to_lowercase();
                    let action = format!("{:?}", intent.action).to_lowercase();
                    let slots: std::collections::HashMap<String, serde_json::Value> = intent.slots
                        .iter()
                        .map(|(k, v)| (k.clone(), v.value.clone()))
                        .collect();

                    (StatusCode::OK, Json(ClassifyIntentResponse {
                        success: true,
                        result: Some(ClassifyResult {
                            domain,
                            action,
                            object: intent.object.clone(),
                            slots,
                            confidence: intent.confidence,
                            needs_disambiguation: false,
                            disambiguation_reasons: vec![],
                            raw_llm_response: intent.reasoning.clone(),
                        }),
                        needs_disambiguation: requires_confirmation,
                        clarification: if requires_confirmation {
                            Some(ClarificationInfo {
                                question: format!("即将执行操作，{}确认吗？", effect_summary.unwrap_or_default()),
                                options: vec!["确认".to_string(), "取消".to_string()],
                                default_option: Some(0),
                                clarification_type: "confirmation".to_string(),
                            })
                        } else {
                            None
                        },
                        trace_id: Some(trace_id),
                        error: None,
                    }))
                }
                ClassifyOnlyResult::NeedsClarification { intent, clarification, confidence } => {
                    // 需要澄清
                    let domain = format!("{:?}", intent.domain).to_lowercase();
                    let action = format!("{:?}", intent.action).to_lowercase();

                    (StatusCode::OK, Json(ClassifyIntentResponse {
                        success: true,
                        result: Some(ClassifyResult {
                            domain,
                            action,
                            object: intent.object.clone(),
                            slots: intent.slots.iter().map(|(k, v)| (k.clone(), v.value.clone())).collect(),
                            confidence,
                            needs_disambiguation: true,
                            disambiguation_reasons: intent.disambiguation_reasons.clone(),
                            raw_llm_response: intent.reasoning.clone(),
                        }),
                        needs_disambiguation: true,
                        clarification: Some(ClarificationInfo {
                            question: clarification.question,
                            options: clarification.options.iter().map(|o| o.label.clone()).collect(),
                            default_option: clarification.options.iter().position(|o| o.is_default),
                            clarification_type: "intent".to_string(),
                        }),
                        trace_id: Some(trace_id),
                        error: None,
                    }))
                }
                ClassifyOnlyResult::Chat { intent, suggested_response } => {
                    // 纯对话
                    (StatusCode::OK, Json(ClassifyIntentResponse {
                        success: true,
                        result: Some(ClassifyResult {
                            domain: "chat".to_string(),
                            action: "respond".to_string(),
                            object: None,
                            slots: std::collections::HashMap::new(),
                            confidence: intent.confidence,
                            needs_disambiguation: false,
                            disambiguation_reasons: vec![],
                            raw_llm_response: suggested_response.or(intent.reasoning),
                        }),
                        needs_disambiguation: false,
                        clarification: None,
                        trace_id: Some(trace_id),
                        error: None,
                    }))
                }
                ClassifyOnlyResult::Cancelled { message } => {
                    // 已取消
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
                        trace_id: Some(trace_id),
                        error: None,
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
                trace_id: Some(trace_id),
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
    use crate::effects::{Effect, EffectOperation};
    
    let trace_id = uuid::Uuid::new_v4().to_string();
    let plan_id = uuid::Uuid::new_v4().to_string();
    
    // 1. 将 IntentPayload 转换为 EffectOperation
    let operation = match req.intent.action.as_str() {
        "create" => EffectOperation::Create,
        "update" => EffectOperation::Update,
        "delete" => EffectOperation::Delete,
        "complete" => EffectOperation::Complete,
        _ => EffectOperation::Update,
    };
    
    // 2. 创建 Effect
    let mut effect = Effect::new(
        &plan_id,
        &trace_id,
        &req.session_id,
        operation,
        &req.intent.domain,
        serde_json::to_value(&req.intent.slots).unwrap_or_default(),
    );
    
    // 3. 检查是否需要确认
    let needs_confirmation = !req.confirmed && matches!(operation, EffectOperation::Delete);
    
    if needs_confirmation {
        // 添加到待确认列表
        effect = effect.with_confirmation_required();
        state.effects_manager.add_pending(&req.session_id, effect).await;
        
        return (StatusCode::OK, Json(ExecuteIntentResponse {
            success: true,
            requires_confirmation: true,
            confirmation: Some(ConfirmationInfo {
                risk_level: "high".to_string(),
                message: format!("即将{}{}，确认吗？", req.intent.action, req.intent.domain),
                changes_summary: vec![format!("{} {}", req.intent.action, req.intent.domain)],
            }),
            result: None,
            error: None,
        }));
    }
    
    // 4. 直接执行
    match state.effects_manager.apply(&mut effect).await {
        Ok(result) => {
            (StatusCode::OK, Json(ExecuteIntentResponse {
                success: true,
                requires_confirmation: false,
                confirmation: None,
                result: Some(ExecutionResultInfo {
                    effect_ids: vec![result.effect_id],
                    message: result.message,
                    data: result.data,
                }),
                error: None,
            }))
        }
        Err(e) => {
            (StatusCode::OK, Json(ExecuteIntentResponse {
                success: false,
                requires_confirmation: false,
                confirmation: None,
                result: None,
                error: Some(e.to_string()),
            }))
        }
    }
}

/// 处理澄清回复
pub async fn handle_clarification(
    State(state): State<Arc<ApiState>>,
    Json(req): Json<ClarifyRequest>,
) -> impl IntoResponse {
    use crate::conversation::types::{SlotValue, SlotSource};
    use crate::disambiguator::ResponseParser;
    
    // 1. 解析用户的澄清回复
    let parsed = ResponseParser::parse(&req.response, req.selected_option);
    
    // 2. 获取当前活跃的 Flow
    let active_flow = match state.flow_manager.get_active_flow(&req.session_id).await {
        Ok(Some(flow)) => flow,
        Ok(None) => {
            return (StatusCode::OK, Json(ClarifyResponse {
                success: false,
                resolved_intent: None,
                needs_more_info: false,
                next_clarification: None,
                error: Some("没有活跃的对话流程".to_string()),
            }));
        }
        Err(e) => {
            return (StatusCode::INTERNAL_SERVER_ERROR, Json(ClarifyResponse {
                success: false,
                resolved_intent: None,
                needs_more_info: false,
                next_clarification: None,
                error: Some(e.to_string()),
            }));
        }
    };
    
    // 3. 更新 Flow 槽位
    for (slot_name, value) in parsed.extracted_slots {
        let slot_value = SlotValue {
            value: serde_json::Value::String(value),
            confidence: parsed.confidence,
            source: SlotSource::Clarified,
        };
        
        if let Err(e) = state.flow_manager.add_slot(&active_flow.flow_id, &slot_name, slot_value).await {
            tracing::warn!("Failed to add slot {}: {}", slot_name, e);
        }
    }
    
    // 4. 检查是否还需要更多信息
    let updated_flow = state.flow_manager.get_flow(&active_flow.flow_id).await
        .unwrap_or(active_flow);
    
    let missing_slots: Vec<_> = updated_flow.pending_slots.iter()
        .map(|s| s.name.clone())
        .collect();
    
    if !missing_slots.is_empty() {
        // 还需要更多信息
        return (StatusCode::OK, Json(ClarifyResponse {
            success: true,
            resolved_intent: None,
            needs_more_info: true,
            next_clarification: Some(ClarificationInfo {
                question: format!("请提供以下信息：{}", missing_slots.join("、")),
                options: vec![],
                default_option: None,
                clarification_type: "slot".to_string(),
            }),
            error: None,
        }));
    }
    
    // 5. 所有槽位已收集完成，返回解析后的意图
    let resolved_intent = IntentPayload {
        domain: format!("{:?}", updated_flow.flow_type).to_lowercase(),
        action: "create".to_string(),
        object: None,
        slots: updated_flow.collected_slots.iter()
            .map(|(k, v)| (k.clone(), v.value.clone()))
            .collect(),
        confidence: 0.95,
    };
    
    // 完成 Flow
    let _ = state.flow_manager.complete_flow(&updated_flow.flow_id).await;
    
    (StatusCode::OK, Json(ClarifyResponse {
        success: true,
        resolved_intent: Some(resolved_intent),
        needs_more_info: false,
        next_clarification: None,
        error: None,
    }))
}

/// 管理 Flow 状态
pub async fn manage_flow(
    State(state): State<Arc<ApiState>>,
    Json(req): Json<FlowStateRequest>,
) -> impl IntoResponse {
    use crate::conversation::types::{SlotValue, SlotSource};
    
    match req.action {
        FlowAction::GetCurrent => {
            // 获取当前活跃的 Flow
            match state.flow_manager.get_active_flow(&req.session_id).await {
                Ok(Some(flow)) => {
                    (StatusCode::OK, Json(FlowStateResponse {
                        success: true,
                        flow: Some(FlowInfo {
                            flow_id: flow.flow_id,
                            flow_type: format!("{:?}", flow.flow_type),
                            current_step: flow.current_step as usize,
                            total_steps: flow.pending_slots.len() + flow.collected_slots.len(),
                            collected_slots: flow.collected_slots.iter()
                                .map(|(k, v)| (k.clone(), v.value.clone()))
                                .collect(),
                            missing_slots: flow.pending_slots.iter()
                                .map(|s| s.name.clone())
                                .collect(),
                            expires_at: Some(flow.expires_at),
                        }),
                        error: None,
                    }))
                }
                Ok(None) => {
                    (StatusCode::OK, Json(FlowStateResponse {
                        success: true,
                        flow: None,
                        error: None,
                    }))
                }
                Err(e) => {
                    (StatusCode::INTERNAL_SERVER_ERROR, Json(FlowStateResponse {
                        success: false,
                        flow: None,
                        error: Some(e.to_string()),
                    }))
                }
            }
        }
        FlowAction::Cancel => {
            // 取消当前 Flow
            match state.flow_manager.get_active_flow(&req.session_id).await {
                Ok(Some(flow)) => {
                    if let Err(e) = state.flow_manager.cancel_flow(&flow.flow_id).await {
                        return (StatusCode::INTERNAL_SERVER_ERROR, Json(FlowStateResponse {
                            success: false,
                            flow: None,
                            error: Some(e.to_string()),
                        }));
                    }
                    (StatusCode::OK, Json(FlowStateResponse {
                        success: true,
                        flow: None,
                        error: None,
                    }))
                }
                Ok(None) => {
                    (StatusCode::OK, Json(FlowStateResponse {
                        success: false,
                        flow: None,
                        error: Some("没有活跃的 Flow".to_string()),
                    }))
                }
                Err(e) => {
                    (StatusCode::INTERNAL_SERVER_ERROR, Json(FlowStateResponse {
                        success: false,
                        flow: None,
                        error: Some(e.to_string()),
                    }))
                }
            }
        }
        FlowAction::StepBack => {
            // 回退一步
            match state.flow_manager.get_active_flow(&req.session_id).await {
                Ok(Some(flow)) => {
                    match state.flow_manager.step_back(&flow.flow_id).await {
                        Ok(updated_flow) => {
                            (StatusCode::OK, Json(FlowStateResponse {
                                success: true,
                                flow: Some(FlowInfo {
                                    flow_id: updated_flow.flow_id,
                                    flow_type: format!("{:?}", updated_flow.flow_type),
                                    current_step: updated_flow.current_step as usize,
                                    total_steps: updated_flow.pending_slots.len() + updated_flow.collected_slots.len(),
                                    collected_slots: updated_flow.collected_slots.iter()
                                        .map(|(k, v)| (k.clone(), v.value.clone()))
                                        .collect(),
                                    missing_slots: updated_flow.pending_slots.iter()
                                        .map(|s| s.name.clone())
                                        .collect(),
                                    expires_at: Some(updated_flow.expires_at),
                                }),
                                error: None,
                            }))
                        }
                        Err(e) => {
                            (StatusCode::OK, Json(FlowStateResponse {
                                success: false,
                                flow: None,
                                error: Some(e.to_string()),
                            }))
                        }
                    }
                }
                Ok(None) => {
                    (StatusCode::OK, Json(FlowStateResponse {
                        success: false,
                        flow: None,
                        error: Some("没有活跃的 Flow".to_string()),
                    }))
                }
                Err(e) => {
                    (StatusCode::INTERNAL_SERVER_ERROR, Json(FlowStateResponse {
                        success: false,
                        flow: None,
                        error: Some(e.to_string()),
                    }))
                }
            }
        }
        FlowAction::SubmitSlot { slot_name, value } => {
            // 提交槽位值
            match state.flow_manager.get_active_flow(&req.session_id).await {
                Ok(Some(flow)) => {
                    let slot_value = SlotValue {
                        value,
                        confidence: 1.0,
                        source: SlotSource::UserInput,
                    };
                    
                    match state.flow_manager.add_slot(&flow.flow_id, &slot_name, slot_value).await {
                        Ok(updated_flow) => {
                            (StatusCode::OK, Json(FlowStateResponse {
                                success: true,
                                flow: Some(FlowInfo {
                                    flow_id: updated_flow.flow_id,
                                    flow_type: format!("{:?}", updated_flow.flow_type),
                                    current_step: updated_flow.current_step as usize,
                                    total_steps: updated_flow.pending_slots.len() + updated_flow.collected_slots.len(),
                                    collected_slots: updated_flow.collected_slots.iter()
                                        .map(|(k, v)| (k.clone(), v.value.clone()))
                                        .collect(),
                                    missing_slots: updated_flow.pending_slots.iter()
                                        .map(|s| s.name.clone())
                                        .collect(),
                                    expires_at: Some(updated_flow.expires_at),
                                }),
                                error: None,
                            }))
                        }
                        Err(e) => {
                            (StatusCode::OK, Json(FlowStateResponse {
                                success: false,
                                flow: None,
                                error: Some(e.to_string()),
                            }))
                        }
                    }
                }
                Ok(None) => {
                    (StatusCode::OK, Json(FlowStateResponse {
                        success: false,
                        flow: None,
                        error: Some("没有活跃的 Flow".to_string()),
                    }))
                }
                Err(e) => {
                    (StatusCode::INTERNAL_SERVER_ERROR, Json(FlowStateResponse {
                        success: false,
                        flow: None,
                        error: Some(e.to_string()),
                    }))
                }
            }
        }
    }
}

/// 查询 Trace
pub async fn query_traces(
    State(state): State<Arc<ApiState>>,
    Json(req): Json<TraceQueryRequest>,
) -> impl IntoResponse {
    use crate::trace::TraceQuery;
    
    // 1. 如果指定了 trace_id，返回详情
    if let Some(trace_id) = req.trace_id {
        match state.trace_logger.get_trace(&trace_id).await {
            Some(ctx) => {
                return (StatusCode::OK, Json(TraceResponse {
                    success: true,
                    traces: vec![TraceSummaryInfo {
                        trace_id: ctx.trace_id.clone(),
                        session_id: ctx.session_id.clone(),
                        start_time: ctx.start_time,
                        end_time: ctx.end_time,
                        duration_ms: ctx.duration_ms(),
                        event_count: ctx.events.len(),
                    }],
                    detail: Some(ctx.to_log_json()),
                    error: None,
                }));
            }
            None => {
                return (StatusCode::NOT_FOUND, Json(TraceResponse {
                    success: false,
                    traces: vec![],
                    detail: None,
                    error: Some(format!("Trace not found: {}", trace_id)),
                }));
            }
        }
    }
    
    // 2. 根据查询条件检索 Traces
    let query = TraceQuery {
        session_id: req.session_id,
        start_time: req.start_time,
        end_time: req.end_time,
        limit: req.limit,
    };
    
    let traces = state.trace_logger.query_traces(&query).await;
    
    let trace_summaries: Vec<TraceSummaryInfo> = traces.iter().map(|t| TraceSummaryInfo {
        trace_id: t.trace_id.clone(),
        session_id: t.session_id.clone(),
        start_time: t.start_time,
        end_time: t.end_time,
        duration_ms: t.duration_ms,
        event_count: t.event_count,
    }).collect();
    
    (StatusCode::OK, Json(TraceResponse {
        success: true,
        traces: trace_summaries,
        detail: None,
        error: None,
    }))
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


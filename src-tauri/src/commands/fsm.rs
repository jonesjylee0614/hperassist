//! FSM 状态机相关命令
//!
//! 提供对话状态机、意图识别、澄清、Flow 管理等功能的 Tauri 命令

use tauri::State;
use std::sync::Arc;

use crate::conversation::{Orchestrator, OrchestratorResponse};
use crate::effects::EffectsManager;
use crate::flow::FlowManager;
use crate::trace::TraceLogger;
use crate::session::SessionManager;

/// FSM 状态管理
pub struct FsmState {
    pub orchestrator: Arc<Orchestrator>,
    pub effects_manager: Arc<EffectsManager>,
    pub flow_manager: Arc<FlowManager>,
    pub trace_logger: Arc<TraceLogger>,
    pub session_manager: Arc<SessionManager>,
}

impl FsmState {
    pub fn new(
        orchestrator: Arc<Orchestrator>,
        effects_manager: Arc<EffectsManager>,
        flow_manager: Arc<FlowManager>,
        trace_logger: Arc<TraceLogger>,
        session_manager: Arc<SessionManager>,
    ) -> Self {
        Self {
            orchestrator,
            effects_manager,
            flow_manager,
            trace_logger,
            session_manager,
        }
    }
}

// ============================================================================
// 响应类型
// ============================================================================

#[derive(serde::Serialize)]
pub struct FsmProcessResponse {
    pub success: bool,
    pub response_type: String,
    pub message: Option<String>,
    pub clarification: Option<ClarificationData>,
    pub confirmation: Option<ConfirmationData>,
    pub effects: Vec<String>,
    pub error: Option<String>,
}

#[derive(serde::Serialize)]
pub struct ClarificationData {
    pub question: String,
    pub options: Vec<ClarificationOption>,
    pub default_option: Option<String>,
}

#[derive(serde::Serialize)]
pub struct ClarificationOption {
    pub label: String,
    pub value: String,
    pub is_default: bool,
}

#[derive(serde::Serialize)]
pub struct ConfirmationData {
    pub message: String,
    pub pending_effects: Vec<String>,
}

#[derive(serde::Serialize)]
pub struct FlowStateData {
    pub flow_id: String,
    pub flow_type: String,
    pub current_step: usize,
    pub total_steps: usize,
    pub collected_slots: std::collections::HashMap<String, serde_json::Value>,
    pub missing_slots: Vec<String>,
    pub expires_at: Option<i64>,
}

#[derive(serde::Serialize)]
pub struct FsmStateData {
    pub session_id: String,
    pub current_state: String,
    pub active_flow: Option<FlowStateData>,
}

// ============================================================================
// 命令
// ============================================================================

/// 处理用户输入（FSM 主入口）
#[tauri::command]
pub async fn fsm_process(
    session_id: String,
    input: String,
    state: State<'_, FsmState>,
) -> Result<FsmProcessResponse, String> {
    // 启动 Trace
    let mut trace = state.trace_logger.start_trace(&session_id).await;
    trace.record_user_input(&input);
    
    // 处理输入
    let result = state.orchestrator.process(&session_id, &input).await;
    
    // 转换响应
    let response = match result {
        Ok(response) => match response {
            OrchestratorResponse::Clarification { request } => {
                trace.record_clarification_sent(&request.question, &request.options.iter().map(|o| o.label.clone()).collect::<Vec<_>>());
                
                FsmProcessResponse {
                    success: true,
                    response_type: "clarification".to_string(),
                    message: None,
                    clarification: Some(ClarificationData {
                        question: request.question,
                        options: request.options.into_iter().map(|o| ClarificationOption {
                            label: o.label,
                            value: o.value,
                            is_default: o.is_default,
                        }).collect(),
                        default_option: request.default_option,
                    }),
                    confirmation: None,
                    effects: vec![],
                    error: None,
                }
            }
            OrchestratorResponse::ConfirmationRequired { confirmation, pending_effects } => {
                // 从 ConfirmationMessage 提取消息文本
                let message = match &confirmation {
                    crate::conversation::ConfirmationMessage::None => "无需确认".to_string(),
                    crate::conversation::ConfirmationMessage::Simple { message, .. } => message.clone(),
                    crate::conversation::ConfirmationMessage::Detailed { message, .. } => message.clone(),
                    crate::conversation::ConfirmationMessage::Critical { message, .. } => message.clone(),
                };
                
                FsmProcessResponse {
                    success: true,
                    response_type: "confirmation_required".to_string(),
                    message: None,
                    clarification: None,
                    confirmation: Some(ConfirmationData {
                        message,
                        pending_effects,
                    }),
                    effects: vec![],
                    error: None,
                }
            }
            OrchestratorResponse::ExecutionResult { success, message, effects } => {
                for effect_id in &effects {
                    trace.record_effect_executed(effect_id, "execute", "unknown", success);
                }
                
                FsmProcessResponse {
                    success,
                    response_type: "execution_result".to_string(),
                    message: Some(message),
                    clarification: None,
                    confirmation: None,
                    effects,
                    error: None,
                }
            }
            OrchestratorResponse::Chat { message } => {
                FsmProcessResponse {
                    success: true,
                    response_type: "chat".to_string(),
                    message: Some(message),
                    clarification: None,
                    confirmation: None,
                    effects: vec![],
                    error: None,
                }
            }
            OrchestratorResponse::Cancelled { message } => {
                FsmProcessResponse {
                    success: true,
                    response_type: "cancelled".to_string(),
                    message: Some(message),
                    clarification: None,
                    confirmation: None,
                    effects: vec![],
                    error: None,
                }
            }
            OrchestratorResponse::PlanError { errors } => {
                trace.record_error(&errors.join("; "), Some("plan_error"));
                
                FsmProcessResponse {
                    success: false,
                    response_type: "error".to_string(),
                    message: None,
                    clarification: None,
                    confirmation: None,
                    effects: vec![],
                    error: Some(errors.join("; ")),
                }
            }
        },
        Err(e) => {
            trace.record_error(&e.to_string(), Some("process_error"));
            
            FsmProcessResponse {
                success: false,
                response_type: "error".to_string(),
                message: None,
                clarification: None,
                confirmation: None,
                effects: vec![],
                error: Some(e.to_string()),
            }
        }
    };
    
    // 完成 Trace
    let _ = state.trace_logger.finish_trace(&mut trace).await;
    
    Ok(response)
}

/// 获取 FSM 状态
#[tauri::command]
pub async fn fsm_get_state(
    session_id: String,
    state: State<'_, FsmState>,
) -> Result<FsmStateData, String> {
    // 获取 FSM 状态
    let fsm_state = state.orchestrator.get_fsm_state(&session_id).await
        .map(|s| format!("{:?}", s))
        .unwrap_or_else(|| "Idle".to_string());
    
    // 获取活跃 Flow
    let active_flow = match state.flow_manager.get_active_flow(&session_id).await {
        Ok(Some(flow)) => Some(FlowStateData {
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
        _ => None,
    };
    
    Ok(FsmStateData {
        session_id,
        current_state: fsm_state,
        active_flow,
    })
}

/// 取消当前 Flow
#[tauri::command]
pub async fn fsm_cancel_flow(
    session_id: String,
    state: State<'_, FsmState>,
) -> Result<bool, String> {
    match state.flow_manager.get_active_flow(&session_id).await {
        Ok(Some(flow)) => {
            state.flow_manager.cancel_flow(&flow.flow_id).await
                .map_err(|e| e.to_string())?;
            Ok(true)
        }
        Ok(None) => Ok(false),
        Err(e) => Err(e.to_string()),
    }
}

/// 回退 Flow 一步
#[tauri::command]
pub async fn fsm_step_back(
    session_id: String,
    state: State<'_, FsmState>,
) -> Result<Option<FlowStateData>, String> {
    match state.flow_manager.get_active_flow(&session_id).await {
        Ok(Some(flow)) => {
            match state.flow_manager.step_back(&flow.flow_id).await {
                Ok(updated_flow) => Ok(Some(FlowStateData {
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
                })),
                Err(e) => Err(e.to_string()),
            }
        }
        Ok(None) => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

/// 确认待执行的 Effects
#[tauri::command]
pub async fn fsm_confirm_effects(
    session_id: String,
    state: State<'_, FsmState>,
) -> Result<Vec<String>, String> {
    // 确认所有待执行的 Effects
    state.effects_manager.confirm_all(&session_id).await
        .map_err(|e| e.to_string())?;
    
    // 批量执行
    let results = state.effects_manager.apply_batch(&session_id).await
        .map_err(|e| e.to_string())?;
    
    Ok(results.into_iter().map(|r| r.message).collect())
}

/// 获取审计日志
#[tauri::command]
pub async fn fsm_get_audit_log(
    trace_id: Option<String>,
    limit: Option<usize>,
    state: State<'_, FsmState>,
) -> Result<Vec<serde_json::Value>, String> {
    let logs = state.effects_manager
        .get_audit_log(trace_id.as_deref(), limit.unwrap_or(100))
        .await;
    
    Ok(logs.into_iter().map(|log| serde_json::to_value(log).unwrap_or_default()).collect())
}

/// 获取 Trace 统计
#[tauri::command]
pub async fn fsm_trace_stats(
    state: State<'_, FsmState>,
) -> Result<serde_json::Value, String> {
    let stats = state.trace_logger.stats().await;
    serde_json::to_value(stats).map_err(|e| e.to_string())
}

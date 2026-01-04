//! 安全相关命令

use serde::{Deserialize, Serialize};
use tauri::State;
use crate::db::Database;
use crate::db::models::audit::AuditLogEntry;
use crate::db::repository::AuditRepository;
use crate::error::AppResult;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PolicyCheckRequest {
    pub action: String,
    #[serde(rename = "securityLevel")]
    pub security_level: u8,
    #[serde(rename = "targetId")]
    pub target_id: Option<String>,
    #[serde(rename = "toolRisk")]
    pub tool_risk: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PolicyCheckResponse {
    pub decision: String,
    pub reason: Option<String>,
    #[serde(rename = "requiresConfirmation")]
    pub requires_confirmation: Option<bool>,
    #[serde(rename = "confirmationMessage")]
    pub confirmation_message: Option<String>,
}

#[tauri::command]
pub async fn unlock_database(
    db: State<'_, Database>,
    password: String,
) -> AppResult<()> {
    db.unlock(&password)
}

#[tauri::command]
pub async fn lock_database(
    db: State<'_, Database>,
) -> AppResult<()> {
    db.lock()
}

#[tauri::command]
pub async fn check_policy(
    request: PolicyCheckRequest,
) -> AppResult<PolicyCheckResponse> {
    // 策略检查逻辑
    let decision = match (request.action.as_str(), request.security_level) {
        // L3 Air-gapped: 永不离开本机
        (_, 3) if request.action != "view" => {
            return Ok(PolicyCheckResponse {
                decision: "deny".to_string(),
                reason: Some("L3 级别数据不允许外发".to_string()),
                requires_confirmation: None,
                confirmation_message: None,
            });
        }
        
        // L2 Secret: 默认不送 LLM
        ("send_to_llm", 2) => {
            return Ok(PolicyCheckResponse {
                decision: "confirm".to_string(),
                reason: Some("L2 级别数据默认不发送到 LLM".to_string()),
                requires_confirmation: Some(true),
                confirmation_message: Some("此内容为秘密级别，确定要发送到 AI 吗？".to_string()),
            });
        }
        
        // L2 Secret: 同步需要加密
        ("sync", 2) => "allow",
        
        // 其他情况默认允许
        _ => "allow",
    };

    Ok(PolicyCheckResponse {
        decision: decision.to_string(),
        reason: None,
        requires_confirmation: None,
        confirmation_message: None,
    })
}

#[tauri::command]
pub async fn get_audit_logs(
    db: State<'_, Database>,
    limit: i32,
) -> AppResult<Vec<AuditLogEntry>> {
    let conn = db.get_conn()?;
    AuditRepository::list(&conn, limit)
}

#[tauri::command]
pub async fn log_audit(
    db: State<'_, Database>,
    action: String,
    target_id: Option<String>,
    target_type: Option<String>,
    security_level: u8,
    decision: String,
    reason_code: Option<String>,
) -> AppResult<()> {
    let conn = db.get_conn()?;
    let now = chrono::Utc::now().timestamp_millis();
    let id = uuid::Uuid::new_v4().to_string();

    let log = AuditLogEntry {
        id,
        action,
        target_id,
        target_type,
        security_level,
        decision,
        reason_code,
        context_hash: None,
        created_at: now,
    };

    AuditRepository::create(&conn, &log)
}


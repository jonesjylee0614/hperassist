//! Audit Log 数据模型

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditLogEntry {
    pub id: String,
    pub action: String,
    #[serde(rename = "targetId")]
    pub target_id: Option<String>,
    #[serde(rename = "targetType")]
    pub target_type: Option<String>,
    #[serde(rename = "securityLevel")]
    pub security_level: u8,
    pub decision: String,
    #[serde(rename = "reasonCode")]
    pub reason_code: Option<String>,
    #[serde(rename = "contextHash")]
    pub context_hash: Option<String>,
    #[serde(rename = "createdAt")]
    pub created_at: i64,
}


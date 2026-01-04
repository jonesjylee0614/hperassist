//! Audit Log 数据访问层

use rusqlite::{Connection, params};
use crate::db::models::audit::AuditLogEntry;
use crate::error::AppResult;

pub struct AuditRepository;

impl AuditRepository {
    /// 获取审计日志
    pub fn list(conn: &Connection, limit: i32) -> AppResult<Vec<AuditLogEntry>> {
        let mut stmt = conn.prepare(
            "SELECT id, action, target_id, target_type, security_level, decision, 
                    reason_code, context_hash, created_at 
             FROM audit_log ORDER BY created_at DESC LIMIT ?"
        )?;

        let logs: Vec<AuditLogEntry> = stmt.query_map(params![limit], |row| {
            Ok(AuditLogEntry {
                id: row.get(0)?,
                action: row.get(1)?,
                target_id: row.get(2).ok(),
                target_type: row.get(3).ok(),
                security_level: row.get::<_, i32>(4).unwrap_or(1) as u8,
                decision: row.get(5)?,
                reason_code: row.get(6).ok(),
                context_hash: row.get(7).ok(),
                created_at: row.get(8)?,
            })
        })?.filter_map(|r| r.ok()).collect();

        Ok(logs)
    }

    /// 创建审计日志
    pub fn create(conn: &Connection, log: &AuditLogEntry) -> AppResult<()> {
        conn.execute(
            "INSERT INTO audit_log (id, action, target_id, target_type, security_level, 
                                   decision, reason_code, context_hash, created_at) 
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
            params![
                log.id,
                log.action,
                log.target_id,
                log.target_type,
                log.security_level as i32,
                log.decision,
                log.reason_code,
                log.context_hash,
                log.created_at,
            ],
        )?;
        Ok(())
    }
}


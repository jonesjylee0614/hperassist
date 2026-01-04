//! 记录适配器

use std::sync::Arc;
use rusqlite::params;
use serde::{Deserialize, Serialize};

use crate::db::Database;
use crate::error::{AppError, AppResult};

/// 记录数据
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntryData {
    pub id: Option<String>,
    pub content: String,
    pub entry_type: Option<String>,
    pub security_level: Option<i32>,
    pub source: Option<String>,
    pub created_at: Option<i64>,
    pub updated_at: Option<i64>,
}

/// 记录适配器
pub struct EntryAdapter {
    db: Arc<Database>,
}

impl EntryAdapter {
    pub fn new(db: Arc<Database>) -> Self {
        Self { db }
    }

    /// 创建记录
    pub async fn create(&self, data: &serde_json::Value) -> AppResult<String> {
        let entry: EntryData = serde_json::from_value(data.clone())
            .map_err(|e| AppError::InvalidInput(format!("Invalid entry data: {}", e)))?;

        let id = uuid::Uuid::new_v4().to_string();
        let now = chrono::Utc::now().timestamp_millis();

        let conn = self.db.get_conn()?;
        conn.execute(
            r#"
            INSERT INTO entries (id, content, entry_type, security_level, source, created_at, updated_at)
            VALUES (?, ?, ?, ?, ?, ?, ?)
            "#,
            params![
                id,
                entry.content,
                entry.entry_type.unwrap_or_else(|| "note".to_string()),
                entry.security_level.unwrap_or(1),
                entry.source.unwrap_or_else(|| "user".to_string()),
                now,
                now,
            ],
        )?;

        tracing::info!("Created entry: {}", id);
        Ok(id)
    }

    /// 更新记录
    pub async fn update(&self, id: &str, data: &serde_json::Value) -> AppResult<()> {
        let entry: EntryData = serde_json::from_value(data.clone())
            .map_err(|e| AppError::InvalidInput(format!("Invalid entry data: {}", e)))?;

        let now = chrono::Utc::now().timestamp_millis();

        let conn = self.db.get_conn()?;
        let updated = conn.execute(
            r#"
            UPDATE entries
            SET content = COALESCE(?, content),
                entry_type = COALESCE(?, entry_type),
                security_level = COALESCE(?, security_level),
                updated_at = ?
            WHERE id = ?
            "#,
            params![
                Some(&entry.content),
                entry.entry_type,
                entry.security_level,
                now,
                id,
            ],
        )?;

        if updated == 0 {
            return Err(AppError::NotFound(format!("Entry not found: {}", id)));
        }

        tracing::info!("Updated entry: {}", id);
        Ok(())
    }

    /// 删除记录
    pub async fn delete(&self, id: &str) -> AppResult<()> {
        let conn = self.db.get_conn()?;
        let deleted = conn.execute("DELETE FROM entries WHERE id = ?", params![id])?;

        if deleted == 0 {
            return Err(AppError::NotFound(format!("Entry not found: {}", id)));
        }

        tracing::info!("Deleted entry: {}", id);
        Ok(())
    }

    /// 获取记录快照
    pub async fn snapshot(&self, id: &str) -> AppResult<serde_json::Value> {
        let conn = self.db.get_conn()?;

        let entry = conn.query_row(
            r#"
            SELECT id, content, entry_type, security_level, source, created_at, updated_at
            FROM entries
            WHERE id = ?
            "#,
            params![id],
            |row| {
                Ok(EntryData {
                    id: Some(row.get(0)?),
                    content: row.get(1)?,
                    entry_type: row.get(2)?,
                    security_level: row.get(3)?,
                    source: row.get(4)?,
                    created_at: row.get(5)?,
                    updated_at: row.get(6)?,
                })
            },
        ).map_err(|_| AppError::NotFound(format!("Entry not found: {}", id)))?;

        serde_json::to_value(entry)
            .map_err(|e| AppError::Internal(format!("Failed to serialize entry: {}", e)))
    }

    /// 恢复记录
    pub async fn restore(&self, id: &str, snapshot: &serde_json::Value) -> AppResult<()> {
        let entry: EntryData = serde_json::from_value(snapshot.clone())
            .map_err(|e| AppError::InvalidInput(format!("Invalid snapshot: {}", e)))?;

        let conn = self.db.get_conn()?;
        conn.execute(
            r#"
            INSERT OR REPLACE INTO entries (id, content, entry_type, security_level, source, created_at, updated_at)
            VALUES (?, ?, ?, ?, ?, ?, ?)
            "#,
            params![
                id,
                entry.content,
                entry.entry_type,
                entry.security_level,
                entry.source,
                entry.created_at,
                entry.updated_at,
            ],
        )?;

        tracing::info!("Restored entry: {}", id);
        Ok(())
    }

    /// 获取记录
    pub async fn get(&self, id: &str) -> AppResult<EntryData> {
        let snapshot = self.snapshot(id).await?;
        serde_json::from_value(snapshot)
            .map_err(|e| AppError::Internal(format!("Failed to deserialize entry: {}", e)))
    }

    /// 搜索记录
    pub async fn search(&self, query: &str, limit: i64) -> AppResult<Vec<EntryData>> {
        let conn = self.db.get_conn()?;

        let search_query = format!("%{}%", query);
        let mut stmt = conn.prepare(
            r#"
            SELECT id, content, entry_type, security_level, source, created_at, updated_at
            FROM entries
            WHERE content LIKE ?
            ORDER BY created_at DESC
            LIMIT ?
            "#,
        )?;

        let entries: Vec<EntryData> = stmt
            .query_map(params![search_query, limit], |row| {
                Ok(EntryData {
                    id: Some(row.get(0)?),
                    content: row.get(1)?,
                    entry_type: row.get(2)?,
                    security_level: row.get(3)?,
                    source: row.get(4)?,
                    created_at: row.get(5)?,
                    updated_at: row.get(6)?,
                })
            })?
            .filter_map(|r| r.ok())
            .collect();

        Ok(entries)
    }
}


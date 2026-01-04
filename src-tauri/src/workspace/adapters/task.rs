//! 任务适配器

use std::sync::Arc;
use rusqlite::params;
use serde::{Deserialize, Serialize};

use crate::db::Database;
use crate::error::{AppError, AppResult};

/// 任务数据
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskData {
    pub id: Option<String>,
    pub title: String,
    pub description: Option<String>,
    pub status: String,
    pub priority: Option<String>,
    pub due_time: Option<i64>,
    pub reminder: Option<i64>,
    pub entry_id: Option<String>,
    pub created_at: Option<i64>,
    pub updated_at: Option<i64>,
}

/// 任务适配器
pub struct TaskAdapter {
    db: Arc<Database>,
}

impl TaskAdapter {
    pub fn new(db: Arc<Database>) -> Self {
        Self { db }
    }

    /// 创建任务
    pub async fn create(&self, data: &serde_json::Value) -> AppResult<String> {
        let task: TaskData = serde_json::from_value(data.clone())
            .map_err(|e| AppError::InvalidInput(format!("Invalid task data: {}", e)))?;

        let id = uuid::Uuid::new_v4().to_string();
        let now = chrono::Utc::now().timestamp_millis();

        let conn = self.db.get_conn()?;
        conn.execute(
            r#"
            INSERT INTO tasks (id, title, description, status, priority, due_time, reminder, entry_id, created_at, updated_at)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
            params![
                id,
                task.title,
                task.description,
                task.status,
                task.priority,
                task.due_time,
                task.reminder,
                task.entry_id,
                now,
                now,
            ],
        )?;

        tracing::info!("Created task: {} - {}", id, task.title);
        Ok(id)
    }

    /// 更新任务
    pub async fn update(&self, id: &str, data: &serde_json::Value) -> AppResult<()> {
        let task: TaskData = serde_json::from_value(data.clone())
            .map_err(|e| AppError::InvalidInput(format!("Invalid task data: {}", e)))?;

        let now = chrono::Utc::now().timestamp_millis();

        let conn = self.db.get_conn()?;
        let updated = conn.execute(
            r#"
            UPDATE tasks
            SET title = COALESCE(?, title),
                description = COALESCE(?, description),
                status = COALESCE(?, status),
                priority = COALESCE(?, priority),
                due_time = COALESCE(?, due_time),
                reminder = COALESCE(?, reminder),
                updated_at = ?
            WHERE id = ?
            "#,
            params![
                Some(&task.title),
                task.description,
                Some(&task.status),
                task.priority,
                task.due_time,
                task.reminder,
                now,
                id,
            ],
        )?;

        if updated == 0 {
            return Err(AppError::NotFound(format!("Task not found: {}", id)));
        }

        tracing::info!("Updated task: {}", id);
        Ok(())
    }

    /// 删除任务
    pub async fn delete(&self, id: &str) -> AppResult<()> {
        let conn = self.db.get_conn()?;
        let deleted = conn.execute("DELETE FROM tasks WHERE id = ?", params![id])?;

        if deleted == 0 {
            return Err(AppError::NotFound(format!("Task not found: {}", id)));
        }

        tracing::info!("Deleted task: {}", id);
        Ok(())
    }

    /// 完成任务
    pub async fn complete(&self, id: &str) -> AppResult<()> {
        let now = chrono::Utc::now().timestamp_millis();

        let conn = self.db.get_conn()?;
        let updated = conn.execute(
            r#"
            UPDATE tasks
            SET status = 'completed', completed_at = ?, updated_at = ?
            WHERE id = ?
            "#,
            params![now, now, id],
        )?;

        if updated == 0 {
            return Err(AppError::NotFound(format!("Task not found: {}", id)));
        }

        tracing::info!("Completed task: {}", id);
        Ok(())
    }

    /// 获取任务快照
    pub async fn snapshot(&self, id: &str) -> AppResult<serde_json::Value> {
        let conn = self.db.get_conn()?;

        let task = conn.query_row(
            r#"
            SELECT id, title, description, status, priority, due_time, reminder, entry_id, created_at, updated_at
            FROM tasks
            WHERE id = ?
            "#,
            params![id],
            |row| {
                Ok(TaskData {
                    id: Some(row.get(0)?),
                    title: row.get(1)?,
                    description: row.get(2)?,
                    status: row.get(3)?,
                    priority: row.get(4)?,
                    due_time: row.get(5)?,
                    reminder: row.get(6)?,
                    entry_id: row.get(7)?,
                    created_at: row.get(8)?,
                    updated_at: row.get(9)?,
                })
            },
        ).map_err(|_| AppError::NotFound(format!("Task not found: {}", id)))?;

        serde_json::to_value(task)
            .map_err(|e| AppError::Internal(format!("Failed to serialize task: {}", e)))
    }

    /// 恢复任务
    pub async fn restore(&self, id: &str, snapshot: &serde_json::Value) -> AppResult<()> {
        let task: TaskData = serde_json::from_value(snapshot.clone())
            .map_err(|e| AppError::InvalidInput(format!("Invalid snapshot: {}", e)))?;

        let conn = self.db.get_conn()?;
        conn.execute(
            r#"
            INSERT OR REPLACE INTO tasks (id, title, description, status, priority, due_time, reminder, entry_id, created_at, updated_at)
            VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
            "#,
            params![
                id,
                task.title,
                task.description,
                task.status,
                task.priority,
                task.due_time,
                task.reminder,
                task.entry_id,
                task.created_at,
                task.updated_at,
            ],
        )?;

        tracing::info!("Restored task: {}", id);
        Ok(())
    }

    /// 获取任务
    pub async fn get(&self, id: &str) -> AppResult<TaskData> {
        let snapshot = self.snapshot(id).await?;
        serde_json::from_value(snapshot)
            .map_err(|e| AppError::Internal(format!("Failed to deserialize task: {}", e)))
    }

    /// 列出任务
    pub async fn list(&self, status: Option<&str>, limit: i64, offset: i64) -> AppResult<Vec<TaskData>> {
        let conn = self.db.get_conn()?;

        let query = if status.is_some() {
            r#"
            SELECT id, title, description, status, priority, due_time, reminder, entry_id, created_at, updated_at
            FROM tasks
            WHERE status = ?
            ORDER BY created_at DESC
            LIMIT ? OFFSET ?
            "#
        } else {
            r#"
            SELECT id, title, description, status, priority, due_time, reminder, entry_id, created_at, updated_at
            FROM tasks
            ORDER BY created_at DESC
            LIMIT ? OFFSET ?
            "#
        };

        let mut stmt = conn.prepare(query)?;

        let tasks: Vec<TaskData> = if let Some(s) = status {
            stmt.query_map(params![s, limit, offset], |row| {
                Ok(TaskData {
                    id: Some(row.get(0)?),
                    title: row.get(1)?,
                    description: row.get(2)?,
                    status: row.get(3)?,
                    priority: row.get(4)?,
                    due_time: row.get(5)?,
                    reminder: row.get(6)?,
                    entry_id: row.get(7)?,
                    created_at: row.get(8)?,
                    updated_at: row.get(9)?,
                })
            })?
            .filter_map(|r| r.ok())
            .collect()
        } else {
            stmt.query_map(params![limit, offset], |row| {
                Ok(TaskData {
                    id: Some(row.get(0)?),
                    title: row.get(1)?,
                    description: row.get(2)?,
                    status: row.get(3)?,
                    priority: row.get(4)?,
                    due_time: row.get(5)?,
                    reminder: row.get(6)?,
                    entry_id: row.get(7)?,
                    created_at: row.get(8)?,
                    updated_at: row.get(9)?,
                })
            })?
            .filter_map(|r| r.ok())
            .collect()
        };

        Ok(tasks)
    }
}


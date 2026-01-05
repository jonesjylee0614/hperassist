//! Task 数据访问层

use rusqlite::{Connection, params, Row};
use crate::db::models::task::*;
use crate::error::{AppError, AppResult};

pub struct TaskRepository;

impl TaskRepository {
    /// 获取 Task 列表
    pub fn list(conn: &Connection, query: &TaskListQuery) -> AppResult<Vec<Task>> {
        tracing::info!("TaskRepository: Listing tasks with query: status={:?}, limit={:?}, offset={:?}", 
            query.status, query.limit, query.offset);
        let mut sql = String::from(
            "SELECT id, entry_id, title_cipher, description_cipher, status, priority, 
                    due_date, completed_at, security_level, tags, created_at, updated_at 
             FROM tasks WHERE 1=1"
        );

        if let Some(ref status) = query.status {
            sql.push_str(&format!(" AND status = '{}'", status));
        }
        
        if let Some(priority) = query.priority {
            sql.push_str(&format!(" AND priority = {}", priority));
        }
        
        if let Some(security_level) = query.security_level {
            sql.push_str(&format!(" AND security_level = {}", security_level));
        }
        
        if let Some(due_after) = query.due_after {
            sql.push_str(&format!(" AND due_date >= {}", due_after));
        }
        
        if let Some(due_before) = query.due_before {
            sql.push_str(&format!(" AND due_date <= {}", due_before));
        }

        sql.push_str(" ORDER BY priority DESC, due_date ASC, created_at DESC");
        
        // P1-2: 支持分页
        if let Some(limit) = query.limit {
            sql.push_str(&format!(" LIMIT {}", limit));
            if let Some(offset) = query.offset {
                sql.push_str(&format!(" OFFSET {}", offset));
            }
        }

        tracing::debug!("TaskRepository: Executing SQL: {}", sql);
        let mut stmt = conn.prepare(&sql)?;
        let tasks: Vec<Task> = stmt.query_map([], |row| {
            Ok(Self::row_to_task(row))
        })?.filter_map(|r| r.ok()).collect();

        tracing::info!("TaskRepository: Found {} tasks", tasks.len());
        Ok(tasks)
    }

    /// 获取单个 Task
    pub fn get(conn: &Connection, id: &str) -> AppResult<Task> {
        let mut stmt = conn.prepare(
            "SELECT id, entry_id, title_cipher, description_cipher, status, priority, 
                    due_date, completed_at, security_level, tags, created_at, updated_at 
             FROM tasks WHERE id = ?"
        )?;

        stmt.query_row(params![id], |row| Ok(Self::row_to_task(row)))
            .map_err(|_| AppError::NotFound(format!("Task not found: {}", id)))
    }

    /// 创建 Task
    pub fn create(conn: &Connection, task: &Task, title_cipher: &[u8], desc_cipher: Option<&[u8]>) -> AppResult<()> {
        tracing::info!("TaskRepository: Creating task with id={}, title={}", task.id, task.title);
        let result = conn.execute(
            "INSERT INTO tasks (id, entry_id, title_cipher, description_cipher, status, priority, 
                               due_date, security_level, tags, created_at, updated_at) 
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            params![
                task.id,
                task.entry_id,
                title_cipher,
                desc_cipher,
                task.status,
                task.priority,
                task.due_date,
                task.security_level as i32,
                serde_json::to_string(&task.tags).unwrap_or_default(),
                task.created_at,
                task.updated_at,
            ],
        );
        match result {
            Ok(rows) => {
                tracing::info!("TaskRepository: Task created successfully, {} rows affected", rows);
                Ok(())
            }
            Err(e) => {
                tracing::error!("TaskRepository: Failed to create task: {}", e);
                Err(e.into())
            }
        }
    }

    /// 更新 Task
    pub fn update(conn: &Connection, task: &Task) -> AppResult<()> {
        conn.execute(
            "UPDATE tasks SET status = ?, priority = ?, due_date = ?, 
                             completed_at = ?, tags = ?, updated_at = ? 
             WHERE id = ?",
            params![
                task.status,
                task.priority,
                task.due_date,
                task.completed_at,
                serde_json::to_string(&task.tags).unwrap_or_default(),
                task.updated_at,
                task.id,
            ],
        )?;
        Ok(())
    }

    /// 删除 Task
    pub fn delete(conn: &Connection, id: &str) -> AppResult<()> {
        conn.execute("DELETE FROM tasks WHERE id = ?", params![id])?;
        Ok(())
    }

    fn row_to_task(row: &Row) -> Task {
        // 从 cipher 字段读取内容（目前明文存储）
        let title_cipher: Vec<u8> = row.get(2).unwrap_or_default();
        let title = String::from_utf8(title_cipher).unwrap_or_else(|_| String::from("[解析失败]"));
        
        let desc_cipher: Option<Vec<u8>> = row.get(3).ok();
        let description = desc_cipher.and_then(|d| String::from_utf8(d).ok());
        
        let tags_str: String = row.get(9).unwrap_or_default();
        let tags: Vec<String> = serde_json::from_str(&tags_str).unwrap_or_default();

        Task {
            id: row.get(0).unwrap_or_default(),
            entry_id: row.get(1).ok(),
            title,
            description,
            status: row.get(4).unwrap_or_default(),
            priority: row.get(5).unwrap_or(0),
            due_date: row.get(6).ok(),
            completed_at: row.get(7).ok(),
            security_level: row.get::<_, i32>(8).unwrap_or(1) as u8,
            tags,
            created_at: row.get(10).unwrap_or_default(),
            updated_at: row.get(11).unwrap_or_default(),
        }
    }
}


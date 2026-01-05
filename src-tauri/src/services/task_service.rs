//! Task 服务层
//!
//! 提供任务的统一抽象层，是 tasks 表的唯一访问入口。
//!
//! ## 使用
//!
//! ```rust,ignore
//! let service = TaskService::new(db.clone());
//!
//! // 创建任务
//! let task = service.create(CreateTaskRequest {
//!     title: "跑步".to_string(),
//!     ..Default::default()
//! }).await?;
//!
//! // 完成任务
//! let task = service.complete(&task.id).await?;
//! ```

use std::sync::Arc;
use serde::{Deserialize, Serialize};

use crate::db::Database;
use crate::db::models::task::{Task, CreateTaskRequest, UpdateTaskRequest, TaskListQuery};
use crate::db::repository::TaskRepository;
use crate::error::{AppError, AppResult};

/// 任务服务 - 单一真相源
///
/// 所有上层（v2/v3/FSM/HTTP API）都应该通过这个服务访问任务数据。
pub struct TaskService {
    db: Arc<Database>,
}

impl TaskService {
    /// 创建新的 TaskService 实例
    pub fn new(db: Arc<Database>) -> Self {
        Self { db }
    }

    /// 创建任务
    ///
    /// 返回创建的完整任务实体（包含生成的 ID 和时间戳）
    pub async fn create(&self, req: CreateTaskRequest) -> AppResult<Task> {
        let conn = self.db.get_conn()?;
        let now = chrono::Utc::now().timestamp_millis();
        let id = uuid::Uuid::new_v4().to_string();

        let task = Task {
            id: id.clone(),
            entry_id: req.entry_id.clone(),
            title: req.title.clone(),
            description: req.description.clone(),
            status: "pending".to_string(),
            priority: req.priority.unwrap_or(0),
            due_date: req.due_date,
            completed_at: None,
            security_level: req.security_level.unwrap_or(1),
            tags: req.tags.clone().unwrap_or_default(),
            created_at: now,
            updated_at: now,
        };

        let title_cipher = req.title.as_bytes();
        let desc_cipher = req.description.as_ref().map(|d| d.as_bytes());

        TaskRepository::create(&conn, &task, title_cipher, desc_cipher)?;

        tracing::info!("TaskService: Created task {} - {}", id, req.title);

        // 记录审计日志
        self.audit_log(&conn, "CREATE", &id, Some(&task))?;

        Ok(task)
    }

    /// 更新任务
    ///
    /// 返回更新后的完整任务实体
    pub async fn update(&self, id: &str, req: UpdateTaskRequest) -> AppResult<Task> {
        let conn = self.db.get_conn()?;
        let mut task = TaskRepository::get(&conn, id)?;
        let now = chrono::Utc::now().timestamp_millis();

        // 应用更新
        if let Some(title) = &req.title {
            task.title = title.clone();
        }
        if let Some(description) = &req.description {
            task.description = Some(description.clone());
        }
        if let Some(status) = &req.status {
            task.status = status.clone();
            // 如果状态变为 completed，自动设置 completed_at
            if status == "completed" && task.completed_at.is_none() {
                task.completed_at = Some(now);
            }
        }
        if let Some(priority) = req.priority {
            task.priority = priority;
        }
        if let Some(due_date) = req.due_date {
            task.due_date = Some(due_date);
        }
        if let Some(tags) = &req.tags {
            task.tags = tags.clone();
        }
        task.updated_at = now;

        TaskRepository::update(&conn, &task)?;

        tracing::info!("TaskService: Updated task {}", id);

        // 记录审计日志
        self.audit_log(&conn, "UPDATE", id, Some(&task))?;

        Ok(task)
    }

    /// 完成任务
    ///
    /// 将任务状态设置为 completed，并记录完成时间
    pub async fn complete(&self, id: &str) -> AppResult<Task> {
        let conn = self.db.get_conn()?;
        let mut task = TaskRepository::get(&conn, id)?;
        let now = chrono::Utc::now().timestamp_millis();

        task.status = "completed".to_string();
        task.completed_at = Some(now);
        task.updated_at = now;

        TaskRepository::update(&conn, &task)?;

        tracing::info!("TaskService: Completed task {}", id);

        // 记录审计日志
        self.audit_log(&conn, "COMPLETE", id, Some(&task))?;

        Ok(task)
    }

    /// 删除任务
    ///
    /// 永久删除任务（不可恢复）
    pub async fn delete(&self, id: &str) -> AppResult<()> {
        let conn = self.db.get_conn()?;

        // 先获取任务用于审计
        let task = TaskRepository::get(&conn, id).ok();

        TaskRepository::delete(&conn, id)?;

        tracing::info!("TaskService: Deleted task {}", id);

        // 记录审计日志（记录删除前的状态）
        self.audit_log(&conn, "DELETE", id, task.as_ref())?;

        Ok(())
    }

    /// 获取单个任务
    pub async fn get(&self, id: &str) -> AppResult<Task> {
        let conn = self.db.get_conn()?;
        TaskRepository::get(&conn, id)
    }

    /// 列出任务
    pub async fn list(&self, query: TaskListQuery) -> AppResult<Vec<Task>> {
        let conn = self.db.get_conn()?;
        TaskRepository::list(&conn, &query)
    }

    /// 获取任务快照（用于回滚）
    pub async fn snapshot(&self, id: &str) -> AppResult<serde_json::Value> {
        let task = self.get(id).await?;
        serde_json::to_value(&task)
            .map_err(|e| AppError::Internal(format!("Failed to serialize task: {}", e)))
    }

    /// 从快照恢复任务
    pub async fn restore(&self, id: &str, snapshot: &serde_json::Value) -> AppResult<Task> {
        let task: Task = serde_json::from_value(snapshot.clone())
            .map_err(|e| AppError::InvalidInput(format!("Invalid task snapshot: {}", e)))?;

        let conn = self.db.get_conn()?;

        // 先尝试删除现有记录（如果存在）
        let _ = TaskRepository::delete(&conn, id);

        // 重新创建
        let title_cipher = task.title.as_bytes();
        let desc_cipher = task.description.as_ref().map(|d| d.as_bytes());
        TaskRepository::create(&conn, &task, title_cipher, desc_cipher)?;

        tracing::info!("TaskService: Restored task {}", id);

        // 记录审计日志
        self.audit_log(&conn, "RESTORE", id, Some(&task))?;

        Ok(task)
    }

    /// 检查任务是否存在
    pub async fn exists(&self, id: &str) -> bool {
        self.get(id).await.is_ok()
    }

    /// 统计任务数量
    pub async fn count(&self, status: Option<&str>) -> AppResult<i64> {
        let conn = self.db.get_conn()?;
        
        let count: i64 = if let Some(s) = status {
            conn.query_row(
                "SELECT COUNT(*) FROM tasks WHERE status = ?",
                rusqlite::params![s],
                |row| row.get(0),
            )?
        } else {
            conn.query_row(
                "SELECT COUNT(*) FROM tasks",
                [],
                |row| row.get(0),
            )?
        };

        Ok(count)
    }

    // ========================================================================
    // 私有方法
    // ========================================================================

    /// 记录审计日志
    fn audit_log(
        &self,
        conn: &rusqlite::Connection,
        action: &str,
        resource_id: &str,
        data: Option<&Task>,
    ) -> AppResult<()> {
        let now = chrono::Utc::now().timestamp_millis();
        let data_json = data
            .map(|t| serde_json::to_string(t).unwrap_or_default())
            .unwrap_or_default();

        conn.execute(
            "INSERT INTO audit_log (id, action, target_type, target_id, decision, created_at) 
             VALUES (?, ?, ?, ?, ?, ?)",
            rusqlite::params![
                uuid::Uuid::new_v4().to_string(),
                action,
                "task",
                resource_id,
                if data_json.is_empty() { "OK".to_string() } else { data_json },
                now,
            ],
        )?;

        Ok(())
    }
}

/// 从 JSON Value 创建任务的请求
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateTaskFromJson {
    pub title: String,
    pub description: Option<String>,
    pub priority: Option<i32>,
    pub due_date: Option<i64>,
    pub due_time: Option<i64>, // 兼容 TaskData 的字段名
    pub security_level: Option<u8>,
    pub tags: Option<Vec<String>>,
    pub entry_id: Option<String>,
    pub reminder: Option<i64>, // 兼容 TaskData 的字段
}

impl From<CreateTaskFromJson> for CreateTaskRequest {
    fn from(json: CreateTaskFromJson) -> Self {
        Self {
            title: json.title,
            description: json.description,
            priority: json.priority,
            due_date: json.due_date.or(json.due_time), // 兼容两种字段名
            security_level: json.security_level,
            tags: json.tags,
            entry_id: json.entry_id,
        }
    }
}

impl TaskService {
    /// 从 JSON Value 创建任务（用于 EffectsManager 集成）
    pub async fn create_from_json(&self, data: &serde_json::Value) -> AppResult<Task> {
        let req: CreateTaskFromJson = serde_json::from_value(data.clone())
            .map_err(|e| AppError::InvalidInput(format!("Invalid task data: {}", e)))?;
        
        self.create(req.into()).await
    }

    /// 从 JSON Value 更新任务（用于 EffectsManager 集成）
    pub async fn update_from_json(&self, id: &str, data: &serde_json::Value) -> AppResult<Task> {
        #[derive(Deserialize)]
        struct UpdateJson {
            title: Option<String>,
            description: Option<String>,
            status: Option<String>,
            priority: Option<i32>,
            due_date: Option<i64>,
            tags: Option<Vec<String>>,
        }

        let json: UpdateJson = serde_json::from_value(data.clone())
            .map_err(|e| AppError::InvalidInput(format!("Invalid update data: {}", e)))?;

        self.update(id, UpdateTaskRequest {
            id: id.to_string(),
            title: json.title,
            description: json.description,
            status: json.status,
            priority: json.priority,
            due_date: json.due_date,
            tags: json.tags,
        }).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // 注意：这些测试需要实际数据库连接
    // 在 CI 中可能需要跳过或 mock

    #[tokio::test]
    #[ignore] // 需要实际数据库
    async fn test_create_and_get() {
        // let db = Arc::new(Database::new(":memory:").unwrap());
        // let service = TaskService::new(db);
        //
        // let task = service.create(CreateTaskRequest {
        //     title: "Test Task".to_string(),
        //     ..Default::default()
        // }).await.unwrap();
        //
        // assert_eq!(task.title, "Test Task");
        // assert_eq!(task.status, "pending");
    }

    #[test]
    fn test_create_task_from_json_conversion() {
        let json = CreateTaskFromJson {
            title: "Test".to_string(),
            description: None,
            priority: Some(1),
            due_date: None,
            due_time: Some(12345),
            security_level: Some(2),
            tags: None,
            entry_id: None,
            reminder: None,
        };

        let req: CreateTaskRequest = json.into();
        assert_eq!(req.title, "Test");
        assert_eq!(req.due_date, Some(12345)); // due_time 映射到 due_date
        assert_eq!(req.security_level, Some(2));
    }
}


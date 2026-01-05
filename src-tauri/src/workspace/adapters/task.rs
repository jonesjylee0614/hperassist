//! 任务适配器
//!
//! P1-1 重构：使用 TaskService 作为底层实现
//! 保留原有接口以兼容 WorkspaceState

use std::sync::Arc;
use serde::{Deserialize, Serialize};

use crate::db::Database;
use crate::db::models::task::{CreateTaskRequest, UpdateTaskRequest, TaskListQuery};
use crate::services::TaskService;
use crate::error::{AppError, AppResult};

/// 任务数据（兼容层）
///
/// 注意：这个结构与 db/models/task::Task 不同，是为了保持向后兼容
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskData {
    pub id: Option<String>,
    pub title: String,
    pub description: Option<String>,
    pub status: String,
    pub priority: Option<String>, // 字符串形式，向后兼容
    pub due_time: Option<i64>,    // 兼容字段名
    pub reminder: Option<i64>,    // 兼容字段
    pub entry_id: Option<String>,
    pub created_at: Option<i64>,
    pub updated_at: Option<i64>,
}

impl TaskData {
    /// 从 Task 模型转换
    pub fn from_task(task: &crate::db::models::task::Task) -> Self {
        Self {
            id: Some(task.id.clone()),
            title: task.title.clone(),
            description: task.description.clone(),
            status: task.status.clone(),
            priority: Some(task.priority.to_string()),
            due_time: task.due_date,
            reminder: None, // Task 模型没有 reminder
            entry_id: task.entry_id.clone(),
            created_at: Some(task.created_at),
            updated_at: Some(task.updated_at),
        }
    }
}

/// 任务适配器
///
/// P1-1: 内部使用 TaskService，对外保持原有接口
pub struct TaskAdapter {
    task_service: TaskService,
}

impl TaskAdapter {
    pub fn new(db: Arc<Database>) -> Self {
        Self {
            task_service: TaskService::new(db),
        }
    }

    /// 创建任务
    pub async fn create(&self, data: &serde_json::Value) -> AppResult<String> {
        tracing::info!("TaskAdapter: Creating task with data: {:?}", data);
        // 尝试从 JSON 解析 TaskData（兼容旧格式）
        let task_data: TaskData = serde_json::from_value(data.clone())
            .map_err(|e| {
                tracing::error!("TaskAdapter: Failed to parse task data: {}", e);
                AppError::InvalidInput(format!("Invalid task data: {}", e))
            })?;

        tracing::info!("TaskAdapter: Parsed task data: title={}, description={:?}", 
            task_data.title, task_data.description);

        // 转换为 CreateTaskRequest
        let req = CreateTaskRequest {
            title: task_data.title.clone(),
            description: task_data.description.clone(),
            priority: task_data.priority.and_then(|p| p.parse().ok()),
            due_date: task_data.due_time,
            security_level: Some(1),
            tags: None,
            entry_id: task_data.entry_id.clone(),
        };

        tracing::info!("TaskAdapter: Calling TaskService.create with title: {}", req.title);
        let task = self.task_service.create(req).await?;
        tracing::info!("TaskAdapter: Task created successfully with id: {}", task.id);
        Ok(task.id)
    }

    /// 更新任务
    pub async fn update(&self, id: &str, data: &serde_json::Value) -> AppResult<()> {
        // 尝试从 JSON 解析 TaskData（兼容旧格式）
        let task_data: TaskData = serde_json::from_value(data.clone())
            .map_err(|e| AppError::InvalidInput(format!("Invalid task data: {}", e)))?;

        // 转换为 UpdateTaskRequest
        let req = UpdateTaskRequest {
            id: id.to_string(),
            title: Some(task_data.title),
            description: task_data.description,
            status: Some(task_data.status),
            priority: task_data.priority.and_then(|p| p.parse().ok()),
            due_date: task_data.due_time,
            tags: None,
        };

        self.task_service.update(id, req).await?;
        Ok(())
    }

    /// 删除任务
    pub async fn delete(&self, id: &str) -> AppResult<()> {
        self.task_service.delete(id).await
    }

    /// 完成任务
    pub async fn complete(&self, id: &str) -> AppResult<()> {
        self.task_service.complete(id).await?;
        Ok(())
    }

    /// 获取任务快照
    pub async fn snapshot(&self, id: &str) -> AppResult<serde_json::Value> {
        let task = self.task_service.get(id).await?;
        let task_data = TaskData::from_task(&task);
        serde_json::to_value(task_data)
            .map_err(|e| AppError::Internal(format!("Failed to serialize task: {}", e)))
    }

    /// 恢复任务
    pub async fn restore(&self, id: &str, snapshot: &serde_json::Value) -> AppResult<()> {
        // 从快照恢复
        self.task_service.restore(id, snapshot).await?;
        Ok(())
    }

    /// 获取任务
    pub async fn get(&self, id: &str) -> AppResult<TaskData> {
        let task = self.task_service.get(id).await?;
        Ok(TaskData::from_task(&task))
    }

    /// 列出任务
    pub async fn list(&self, status: Option<&str>, limit: i64, offset: i64) -> AppResult<Vec<TaskData>> {
        let query = TaskListQuery {
            status: status.map(|s| s.to_string()),
            limit: Some(limit),
            offset: Some(offset),
            ..Default::default()
        };

        let tasks = self.task_service.list(query).await?;
        Ok(tasks.iter().map(TaskData::from_task).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_task_data_from_task() {
        let task = crate::db::models::task::Task {
            id: "task_123".to_string(),
            entry_id: None,
            title: "Test Task".to_string(),
            description: Some("Description".to_string()),
            status: "pending".to_string(),
            priority: 2,
            due_date: Some(12345),
            completed_at: None,
            security_level: 1,
            tags: vec!["tag1".to_string()],
            created_at: 1000,
            updated_at: 2000,
        };

        let task_data = TaskData::from_task(&task);
        
        assert_eq!(task_data.id, Some("task_123".to_string()));
        assert_eq!(task_data.title, "Test Task");
        assert_eq!(task_data.priority, Some("2".to_string()));
        assert_eq!(task_data.due_time, Some(12345));
    }
}

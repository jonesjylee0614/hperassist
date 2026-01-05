//! WorkspaceState - 单一真相源
//!
//! 所有数据操作都通过 WorkspaceState 进行

use std::sync::Arc;
use tokio::sync::RwLock;

use super::adapters::{TaskAdapter, EntryAdapter};
use crate::db::Database;
use crate::effects::types::{Effect, EffectOperation, EffectResult};
use crate::error::{AppError, AppResult};

/// Workspace 状态
pub struct WorkspaceState {
    /// 数据库
    db: Arc<Database>,
    /// 任务适配器
    task_adapter: TaskAdapter,
    /// 记录适配器
    entry_adapter: EntryAdapter,
    /// 变更监听器
    change_listeners: RwLock<Vec<Box<dyn ChangeListener + Send + Sync>>>,
}

/// 变更监听器 trait
pub trait ChangeListener {
    fn on_change(&self, change: &WorkspaceChange);
}

/// Workspace 变更
#[derive(Debug, Clone)]
pub struct WorkspaceChange {
    pub resource_type: String,
    pub resource_id: String,
    pub operation: EffectOperation,
    pub timestamp: i64,
    pub trace_id: String,
}

impl WorkspaceState {
    pub fn new(db: Arc<Database>) -> Self {
        Self {
            db: db.clone(),
            task_adapter: TaskAdapter::new(db.clone()),
            entry_adapter: EntryAdapter::new(db),
            change_listeners: RwLock::new(Vec::new()),
        }
    }

    /// 应用 Effect（核心方法）
    pub async fn apply_effect(&self, effect: &mut Effect) -> AppResult<EffectResult> {
        // 根据资源类型分发
        let result = match effect.resource_type.as_str() {
            "task" => self.apply_task_effect(effect).await,
            "entry" => self.apply_entry_effect(effect).await,
            "calendar_event" => self.apply_calendar_effect(effect).await,
            _ => Err(AppError::InvalidInput(format!(
                "Unknown resource type: {}",
                effect.resource_type
            ))),
        };

        // 通知监听器
        if result.is_ok() {
            let change = WorkspaceChange {
                resource_type: effect.resource_type.clone(),
                resource_id: effect.resource_id.clone().unwrap_or_default(),
                operation: effect.operation,
                timestamp: chrono::Utc::now().timestamp_millis(),
                trace_id: effect.trace_id.clone(),
            };
            self.notify_listeners(&change).await;
        }

        result
    }

    /// 获取资源快照（用于回滚）
    pub async fn snapshot(&self, resource_type: &str, resource_id: &str) -> AppResult<serde_json::Value> {
        match resource_type {
            "task" => self.task_adapter.snapshot(resource_id).await,
            "entry" => self.entry_adapter.snapshot(resource_id).await,
            _ => Err(AppError::InvalidInput(format!(
                "Unknown resource type: {}",
                resource_type
            ))),
        }
    }

    /// 恢复资源（回滚）
    pub async fn restore(
        &self,
        resource_type: &str,
        resource_id: &str,
        snapshot: &serde_json::Value,
    ) -> AppResult<()> {
        match resource_type {
            "task" => self.task_adapter.restore(resource_id, snapshot).await,
            "entry" => self.entry_adapter.restore(resource_id, snapshot).await,
            _ => Err(AppError::InvalidInput(format!(
                "Unknown resource type: {}",
                resource_type
            ))),
        }
    }

    /// 添加变更监听器
    pub async fn add_listener(&self, listener: Box<dyn ChangeListener + Send + Sync>) {
        let mut listeners = self.change_listeners.write().await;
        listeners.push(listener);
    }

    // ========================================================================
    // 私有方法
    // ========================================================================

    /// 应用任务 Effect
    async fn apply_task_effect(&self, effect: &Effect) -> AppResult<EffectResult> {
        tracing::info!("WorkspaceState: Applying task effect: operation={:?}, resource_type={}, data={:?}", 
            effect.operation, effect.resource_type, effect.data);
        match effect.operation {
            EffectOperation::Create => {
                tracing::info!("WorkspaceState: Creating task with data: {:?}", effect.data);
                let id = self.task_adapter.create(&effect.data).await?;
                tracing::info!("WorkspaceState: Task created successfully with id: {}", id);
                Ok(EffectResult {
                    effect_id: effect.id.clone(),
                    success: true,
                    message: "任务创建成功".to_string(),
                    data: Some(effect.data.clone()),
                    created_id: Some(id),
                })
            }
            EffectOperation::Update => {
                let id = effect.resource_id.as_ref()
                    .ok_or_else(|| AppError::InvalidInput("Missing resource_id".to_string()))?;
                self.task_adapter.update(id, &effect.data).await?;
                Ok(EffectResult {
                    effect_id: effect.id.clone(),
                    success: true,
                    message: "任务更新成功".to_string(),
                    data: Some(effect.data.clone()),
                    created_id: None,
                })
            }
            EffectOperation::Delete => {
                let id = effect.resource_id.as_ref()
                    .ok_or_else(|| AppError::InvalidInput("Missing resource_id".to_string()))?;
                self.task_adapter.delete(id).await?;
                Ok(EffectResult {
                    effect_id: effect.id.clone(),
                    success: true,
                    message: "任务删除成功".to_string(),
                    data: None,
                    created_id: None,
                })
            }
            EffectOperation::Complete => {
                let id = effect.resource_id.as_ref()
                    .ok_or_else(|| AppError::InvalidInput("Missing resource_id".to_string()))?;
                self.task_adapter.complete(id).await?;
                Ok(EffectResult {
                    effect_id: effect.id.clone(),
                    success: true,
                    message: "任务完成".to_string(),
                    data: None,
                    created_id: None,
                })
            }
        }
    }

    /// 应用记录 Effect
    async fn apply_entry_effect(&self, effect: &Effect) -> AppResult<EffectResult> {
        match effect.operation {
            EffectOperation::Create => {
                let id = self.entry_adapter.create(&effect.data).await?;
                Ok(EffectResult {
                    effect_id: effect.id.clone(),
                    success: true,
                    message: "记录创建成功".to_string(),
                    data: Some(effect.data.clone()),
                    created_id: Some(id),
                })
            }
            EffectOperation::Update => {
                let id = effect.resource_id.as_ref()
                    .ok_or_else(|| AppError::InvalidInput("Missing resource_id".to_string()))?;
                self.entry_adapter.update(id, &effect.data).await?;
                Ok(EffectResult {
                    effect_id: effect.id.clone(),
                    success: true,
                    message: "记录更新成功".to_string(),
                    data: Some(effect.data.clone()),
                    created_id: None,
                })
            }
            EffectOperation::Delete => {
                let id = effect.resource_id.as_ref()
                    .ok_or_else(|| AppError::InvalidInput("Missing resource_id".to_string()))?;
                self.entry_adapter.delete(id).await?;
                Ok(EffectResult {
                    effect_id: effect.id.clone(),
                    success: true,
                    message: "记录删除成功".to_string(),
                    data: None,
                    created_id: None,
                })
            }
            EffectOperation::Complete => {
                Err(AppError::InvalidInput("Entry does not support Complete".to_string()))
            }
        }
    }

    /// 应用日历 Effect（暂未实现）
    async fn apply_calendar_effect(&self, effect: &Effect) -> AppResult<EffectResult> {
        // TODO: 实现日历适配器
        Ok(EffectResult {
            effect_id: effect.id.clone(),
            success: true,
            message: "日历操作成功（模拟）".to_string(),
            data: Some(effect.data.clone()),
            created_id: Some(uuid::Uuid::new_v4().to_string()),
        })
    }

    /// 通知监听器
    async fn notify_listeners(&self, change: &WorkspaceChange) {
        let listeners = self.change_listeners.read().await;
        for listener in listeners.iter() {
            listener.on_change(change);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // 测试需要数据库，这里只做基本结构测试
    #[test]
    fn test_workspace_change() {
        let change = WorkspaceChange {
            resource_type: "task".to_string(),
            resource_id: "task_123".to_string(),
            operation: EffectOperation::Create,
            timestamp: 12345,
            trace_id: "trace_1".to_string(),
        };

        assert_eq!(change.resource_type, "task");
    }
}


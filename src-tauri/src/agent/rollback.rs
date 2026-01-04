//! 回滚机制
//!
//! 提供 Agent 执行过程中的错误回滚能力

use crate::error::{AppError, AppResult};
use std::collections::VecDeque;

/// 回滚操作
pub struct RollbackAction {
    /// 操作描述
    pub description: String,
    /// 回滚函数
    pub execute: Box<dyn FnOnce() -> AppResult<()> + Send>,
}

impl std::fmt::Debug for RollbackAction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RollbackAction")
            .field("description", &self.description)
            .finish()
    }
}

/// 检查点
#[derive(Debug)]
pub struct Checkpoint {
    /// 检查点 ID
    pub id: String,
    /// 检查点名称
    pub name: String,
    /// 创建时间
    pub created_at: i64,
    /// 回滚操作数量
    pub action_count: usize,
}

/// 回滚管理器
pub struct RollbackManager {
    /// 回滚操作栈
    actions: VecDeque<RollbackAction>,
    /// 检查点
    checkpoints: Vec<Checkpoint>,
}

impl RollbackManager {
    /// 创建回滚管理器
    pub fn new() -> Self {
        Self {
            actions: VecDeque::new(),
            checkpoints: Vec::new(),
        }
    }

    /// 添加回滚操作
    pub fn push(&mut self, action: RollbackAction) {
        tracing::debug!("Registering rollback action: {}", action.description);
        self.actions.push_back(action);
    }

    /// 创建检查点
    pub fn create_checkpoint(&mut self, name: impl Into<String>) -> String {
        let id = uuid::Uuid::new_v4().to_string();
        let checkpoint = Checkpoint {
            id: id.clone(),
            name: name.into(),
            created_at: chrono::Utc::now().timestamp(),
            action_count: self.actions.len(),
        };
        
        tracing::info!("Created checkpoint: {} ({})", checkpoint.name, checkpoint.id);
        self.checkpoints.push(checkpoint);
        
        id
    }

    /// 回滚到指定检查点
    pub async fn rollback_to(&mut self, checkpoint_id: &str) -> AppResult<()> {
        // 找到检查点
        let checkpoint_idx = self.checkpoints.iter()
            .position(|c| c.id == checkpoint_id)
            .ok_or_else(|| AppError::Internal(format!("Checkpoint not found: {}", checkpoint_id)))?;
        
        let checkpoint = &self.checkpoints[checkpoint_idx];
        let target_count = checkpoint.action_count;
        
        tracing::info!(
            "Rolling back to checkpoint: {} ({} actions to undo)",
            checkpoint.name,
            self.actions.len() - target_count
        );

        // 执行回滚操作
        while self.actions.len() > target_count {
            if let Some(action) = self.actions.pop_back() {
                tracing::debug!("Executing rollback: {}", action.description);
                if let Err(e) = (action.execute)() {
                    tracing::error!("Rollback action failed: {}", e);
                    // 继续执行其他回滚操作
                }
            }
        }

        // 移除该检查点之后的所有检查点
        self.checkpoints.truncate(checkpoint_idx + 1);

        Ok(())
    }

    /// 回滚所有操作
    pub async fn rollback_all(&mut self) -> AppResult<()> {
        tracing::info!("Rolling back all {} actions", self.actions.len());

        let mut errors = Vec::new();

        while let Some(action) = self.actions.pop_back() {
            tracing::debug!("Executing rollback: {}", action.description);
            if let Err(e) = (action.execute)() {
                tracing::error!("Rollback action failed: {}", e);
                errors.push(e.to_string());
            }
        }

        self.checkpoints.clear();

        if errors.is_empty() {
            Ok(())
        } else {
            Err(AppError::Internal(format!(
                "Some rollback actions failed: {}",
                errors.join("; ")
            )))
        }
    }

    /// 提交（清除所有回滚操作）
    pub fn commit(&mut self) {
        tracing::info!("Committing {} actions", self.actions.len());
        self.actions.clear();
        self.checkpoints.clear();
    }

    /// 获取当前回滚操作数量
    pub fn pending_count(&self) -> usize {
        self.actions.len()
    }

    /// 获取检查点列表
    pub fn list_checkpoints(&self) -> &[Checkpoint] {
        &self.checkpoints
    }
}

impl Default for RollbackManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[tokio::test]
    async fn test_rollback_all() {
        let mut manager = RollbackManager::new();
        let counter = Arc::new(Mutex::new(0));

        // 添加操作
        for i in 0..3 {
            let c = counter.clone();
            manager.push(RollbackAction {
                description: format!("Action {}", i),
                execute: Box::new(move || {
                    *c.lock().unwrap() += 1;
                    Ok(())
                }),
            });
        }

        assert_eq!(manager.pending_count(), 3);

        // 回滚
        manager.rollback_all().await.unwrap();

        assert_eq!(manager.pending_count(), 0);
        assert_eq!(*counter.lock().unwrap(), 3);
    }

    #[tokio::test]
    async fn test_checkpoint() {
        let mut manager = RollbackManager::new();
        let counter = Arc::new(Mutex::new(0));

        // 添加第一批操作
        for i in 0..2 {
            let c = counter.clone();
            manager.push(RollbackAction {
                description: format!("Action {}", i),
                execute: Box::new(move || {
                    *c.lock().unwrap() += 1;
                    Ok(())
                }),
            });
        }

        // 创建检查点
        let checkpoint = manager.create_checkpoint("After first batch");

        // 添加第二批操作
        for i in 2..5 {
            let c = counter.clone();
            manager.push(RollbackAction {
                description: format!("Action {}", i),
                execute: Box::new(move || {
                    *c.lock().unwrap() += 1;
                    Ok(())
                }),
            });
        }

        assert_eq!(manager.pending_count(), 5);

        // 回滚到检查点
        manager.rollback_to(&checkpoint).await.unwrap();

        assert_eq!(manager.pending_count(), 2);
        assert_eq!(*counter.lock().unwrap(), 3); // 只回滚了第二批的3个操作
    }
}

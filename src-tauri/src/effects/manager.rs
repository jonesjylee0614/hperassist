//! Effects 管理器
//!
//! 负责 Effects 的执行、回滚和审计

use std::sync::Arc;
use tokio::sync::RwLock;
use std::collections::HashMap;

use super::types::*;
use crate::db::Database;
use crate::error::{AppError, AppResult};
use crate::workspace::WorkspaceState;

/// Effects 管理器
pub struct EffectsManager {
    /// 数据库引用
    db: Option<Arc<Database>>,
    /// Workspace 状态（用于执行实际数据操作）
    workspace: Option<Arc<WorkspaceState>>,
    /// 待执行的 Effects（按 session_id 分组）
    pending: RwLock<HashMap<String, Vec<Effect>>>,
    /// 已执行的 Effects（用于回滚）
    executed: RwLock<HashMap<String, Vec<Effect>>>,
    /// 审计日志（内存缓存，定期写入 DB）
    audit_log: RwLock<Vec<AuditLogEntry>>,
}

impl EffectsManager {
    /// 创建新的 Effects 管理器
    pub fn new() -> Self {
        Self {
            db: None,
            workspace: None,
            pending: RwLock::new(HashMap::new()),
            executed: RwLock::new(HashMap::new()),
            audit_log: RwLock::new(Vec::new()),
        }
    }

    /// 使用数据库创建 Effects 管理器
    pub fn with_db(db: Arc<Database>) -> Self {
        let workspace = Arc::new(WorkspaceState::new(db.clone()));
        Self {
            db: Some(db),
            workspace: Some(workspace),
            pending: RwLock::new(HashMap::new()),
            executed: RwLock::new(HashMap::new()),
            audit_log: RwLock::new(Vec::new()),
        }
    }

    /// 设置 WorkspaceState
    pub fn with_workspace(mut self, workspace: Arc<WorkspaceState>) -> Self {
        self.workspace = Some(workspace);
        self
    }

    /// 设置数据库（用于审计日志持久化）
    pub fn with_database(mut self, db: Arc<Database>) -> Self {
        self.db = Some(db);
        self
    }

    /// 添加待执行的 Effect
    pub async fn add_pending(&self, session_id: &str, effect: Effect) {
        let mut pending = self.pending.write().await;
        pending
            .entry(session_id.to_string())
            .or_insert_with(Vec::new)
            .push(effect);
    }

    /// 获取 Session 的待执行 Effects
    pub async fn get_pending(&self, session_id: &str) -> Vec<Effect> {
        let pending = self.pending.read().await;
        pending.get(session_id).cloned().unwrap_or_default()
    }

    /// 确认 Effect
    pub async fn confirm_effect(&self, session_id: &str, effect_id: &str) -> AppResult<()> {
        let mut pending = self.pending.write().await;
        if let Some(effects) = pending.get_mut(session_id) {
            if let Some(effect) = effects.iter_mut().find(|e| e.id == effect_id) {
                effect.confirm();
                return Ok(());
            }
        }
        Err(AppError::NotFound(format!("Effect not found: {}", effect_id)))
    }

    /// 确认 Session 的所有待执行 Effects
    pub async fn confirm_all(&self, session_id: &str) -> AppResult<usize> {
        let mut pending = self.pending.write().await;
        if let Some(effects) = pending.get_mut(session_id) {
            let mut count = 0;
            for effect in effects.iter_mut() {
                if effect.requires_confirmation && !effect.user_confirmed {
                    effect.confirm();
                    count += 1;
                }
            }
            return Ok(count);
        }
        Ok(0)
    }

    /// 执行 Effect（核心方法）
    pub async fn apply(&self, effect: &mut Effect) -> AppResult<EffectResult> {
        // 1. 检查是否可以执行
        if !effect.can_execute() {
            if effect.requires_confirmation && !effect.user_confirmed {
                return Err(AppError::ConfirmationRequired(
                    self.generate_confirmation_prompt(effect),
                ));
            }
            return Err(AppError::InvalidState(format!(
                "Effect cannot be executed: status={:?}",
                effect.status
            )));
        }

        // 2. 保存回滚数据（如果是更新/删除）
        if matches!(effect.operation, EffectOperation::Update | EffectOperation::Delete) {
            if let Some(snapshot) = self.snapshot_resource(effect).await? {
                effect.set_rollback_data(snapshot);
            }
        }

        // 3. 执行操作
        effect.mark_executing();
        let result = self.execute_operation(effect).await;

        // 4. 更新状态
        match &result {
            Ok(_r) => {
                effect.mark_completed();
                // 移动到已执行列表
                self.move_to_executed(&effect.session_id, effect.clone()).await;
            }
            Err(e) => {
                effect.mark_failed(&e.to_string());
            }
        }

        // 5. 写入审计日志
        self.write_audit_log(effect).await;

        result
    }

    /// 批量执行 Effects
    pub async fn apply_batch(&self, session_id: &str) -> AppResult<Vec<EffectResult>> {
        let effects = {
            let mut pending = self.pending.write().await;
            pending.remove(session_id).unwrap_or_default()
        };

        let mut results = Vec::new();
        for mut effect in effects {
            match self.apply(&mut effect).await {
                Ok(r) => results.push(r),
                Err(e) => {
                    results.push(EffectResult {
                        effect_id: effect.id.clone(),
                        success: false,
                        message: e.to_string(),
                        data: None,
                        created_id: None,
                    });
                }
            }
        }

        Ok(results)
    }

    /// 回滚 Effect
    pub async fn rollback(&self, effect: &mut Effect) -> AppResult<()> {
        if !effect.can_rollback() {
            return Err(AppError::InvalidState(
                "Effect cannot be rolled back".to_string(),
            ));
        }

        if let Some(rollback_data) = &effect.rollback_data {
            self.restore_resource(effect, rollback_data).await?;
            effect.mark_rolled_back();
            self.write_audit_log(effect).await;
        }

        Ok(())
    }

    /// 批量回滚（按执行时间倒序）
    pub async fn rollback_batch(&self, session_id: &str) -> AppResult<RollbackResult> {
        let effects = {
            let mut executed = self.executed.write().await;
            executed.remove(session_id).unwrap_or_default()
        };

        let mut results = Vec::new();

        // 按执行时间倒序
        let mut sorted_effects = effects;
        sorted_effects.sort_by_key(|e| std::cmp::Reverse(e.executed_at));

        for mut effect in sorted_effects {
            match self.rollback(&mut effect).await {
                Ok(_) => results.push(RollbackItemResult::success(&effect)),
                Err(e) => results.push(RollbackItemResult::failed(&effect, e)),
            }
        }

        Ok(RollbackResult { items: results })
    }

    /// 清除 Session 的待执行 Effects
    pub async fn clear_pending(&self, session_id: &str) -> usize {
        let mut pending = self.pending.write().await;
        pending.remove(session_id).map(|v| v.len()).unwrap_or(0)
    }

    /// 获取审计日志
    pub async fn get_audit_log(&self, trace_id: Option<&str>, limit: usize) -> Vec<AuditLogEntry> {
        let log = self.audit_log.read().await;
        
        let filtered: Vec<_> = if let Some(tid) = trace_id {
            log.iter()
                .filter(|e| e.trace_id == tid)
                .cloned()
                .collect()
        } else {
            log.iter().cloned().collect()
        };

        filtered.into_iter().rev().take(limit).collect()
    }

    // ========================================================================
    // 私有方法
    // ========================================================================

    /// 执行具体操作
    async fn execute_operation(&self, effect: &mut Effect) -> AppResult<EffectResult> {
        // 如果有 WorkspaceState，使用它执行实际操作
        if let Some(workspace) = &self.workspace {
            return workspace.apply_effect(effect).await;
        }

        // 降级模式：模拟执行
        tracing::warn!("EffectsManager: No workspace configured, using mock execution");
        match effect.operation {
            EffectOperation::Create => {
                let created_id = uuid::Uuid::new_v4().to_string();
                Ok(EffectResult {
                    effect_id: effect.id.clone(),
                    success: true,
                    message: format!("Created {} successfully", effect.resource_type),
                    data: Some(effect.data.clone()),
                    created_id: Some(created_id),
                })
            }
            EffectOperation::Update => {
                Ok(EffectResult {
                    effect_id: effect.id.clone(),
                    success: true,
                    message: format!(
                        "Updated {} {} successfully",
                        effect.resource_type,
                        effect.resource_id.as_deref().unwrap_or("unknown")
                    ),
                    data: Some(effect.data.clone()),
                    created_id: None,
                })
            }
            EffectOperation::Delete => {
                Ok(EffectResult {
                    effect_id: effect.id.clone(),
                    success: true,
                    message: format!(
                        "Deleted {} {} successfully",
                        effect.resource_type,
                        effect.resource_id.as_deref().unwrap_or("unknown")
                    ),
                    data: None,
                    created_id: None,
                })
            }
            EffectOperation::Complete => {
                Ok(EffectResult {
                    effect_id: effect.id.clone(),
                    success: true,
                    message: format!(
                        "Completed {} {} successfully",
                        effect.resource_type,
                        effect.resource_id.as_deref().unwrap_or("unknown")
                    ),
                    data: None,
                    created_id: None,
                })
            }
        }
    }

    /// 快照资源（用于回滚）
    async fn snapshot_resource(&self, effect: &Effect) -> AppResult<Option<serde_json::Value>> {
        // 如果有 WorkspaceState，使用它获取快照
        if let Some(workspace) = &self.workspace {
            if let Some(resource_id) = &effect.resource_id {
                let snapshot = workspace.snapshot(&effect.resource_type, resource_id).await?;
                return Ok(Some(snapshot));
            }
            return Ok(None);
        }
        
        // 降级模式：模拟快照
        tracing::warn!("EffectsManager: No workspace configured, using mock snapshot");
        if let Some(resource_id) = &effect.resource_id {
            Ok(Some(serde_json::json!({
                "id": resource_id,
                "snapshot_at": chrono::Utc::now().timestamp_millis(),
                "_original_data": "placeholder"
            })))
        } else {
            Ok(None)
        }
    }

    /// 恢复资源（执行回滚）
    async fn restore_resource(&self, effect: &Effect, rollback_data: &serde_json::Value) -> AppResult<()> {
        // 如果有 WorkspaceState，使用它恢复数据
        if let Some(workspace) = &self.workspace {
            if let Some(resource_id) = &effect.resource_id {
                return workspace.restore(&effect.resource_type, resource_id, rollback_data).await;
            }
            return Ok(());
        }
        
        // 降级模式：模拟恢复
        tracing::warn!("EffectsManager: No workspace configured, using mock restore");
        tracing::info!(
            "Restoring {} {} with data: {:?}",
            effect.resource_type,
            effect.resource_id.as_deref().unwrap_or("unknown"),
            rollback_data
        );
        
        Ok(())
    }

    /// 移动到已执行列表
    async fn move_to_executed(&self, session_id: &str, effect: Effect) {
        let mut executed = self.executed.write().await;
        executed
            .entry(session_id.to_string())
            .or_insert_with(Vec::new)
            .push(effect);
    }

    /// 写入审计日志
    async fn write_audit_log(&self, effect: &Effect) {
        let entry = AuditLogEntry::from(effect);
        
        let mut log = self.audit_log.write().await;
        log.push(entry);

        // 保持日志大小
        if log.len() > 10000 {
            log.drain(0..1000);
        }

        // TODO: 定期写入数据库
    }

    /// 生成确认提示
    fn generate_confirmation_prompt(&self, effect: &Effect) -> String {
        match effect.operation {
            EffectOperation::Create => {
                format!("即将创建 {}，确认吗？", effect.resource_type)
            }
            EffectOperation::Update => {
                format!(
                    "即将更新 {} ({})，确认吗？",
                    effect.resource_type,
                    effect.resource_id.as_deref().unwrap_or("unknown")
                )
            }
            EffectOperation::Delete => {
                format!(
                    "⚠️ 即将删除 {} ({})，此操作不可逆，确认吗？",
                    effect.resource_type,
                    effect.resource_id.as_deref().unwrap_or("unknown")
                )
            }
            EffectOperation::Complete => {
                format!(
                    "即将完成 {} ({})，确认吗？",
                    effect.resource_type,
                    effect.resource_id.as_deref().unwrap_or("unknown")
                )
            }
        }
    }
}

impl Default for EffectsManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_add_and_get_pending() {
        let manager = EffectsManager::new();

        let effect = Effect::new(
            "plan_1",
            "trace_1",
            "session_1",
            EffectOperation::Create,
            "task",
            serde_json::json!({"title": "Test"}),
        );

        manager.add_pending("session_1", effect).await;

        let pending = manager.get_pending("session_1").await;
        assert_eq!(pending.len(), 1);
    }

    #[tokio::test]
    async fn test_apply_effect() {
        let manager = EffectsManager::new();

        let mut effect = Effect::new(
            "plan_1",
            "trace_1",
            "session_1",
            EffectOperation::Create,
            "task",
            serde_json::json!({"title": "Test"}),
        );

        let result = manager.apply(&mut effect).await.unwrap();
        assert!(result.success);
        assert!(result.created_id.is_some());
        assert_eq!(effect.status, EffectStatus::Completed);
    }

    #[tokio::test]
    async fn test_confirmation_required() {
        let manager = EffectsManager::new();

        let mut effect = Effect::new(
            "plan_1",
            "trace_1",
            "session_1",
            EffectOperation::Delete,
            "task",
            serde_json::json!({}),
        )
        .with_resource_id("task_123")
        .with_confirmation_required();

        // 未确认时应该失败
        let result = manager.apply(&mut effect).await;
        assert!(result.is_err());

        // 确认后应该成功
        effect.confirm();
        let result = manager.apply(&mut effect).await.unwrap();
        assert!(result.success);
    }

    #[tokio::test]
    async fn test_rollback() {
        let manager = EffectsManager::new();

        let mut effect = Effect::new(
            "plan_1",
            "trace_1",
            "session_1",
            EffectOperation::Update,
            "task",
            serde_json::json!({"status": "completed"}),
        )
        .with_resource_id("task_123");

        // 执行
        let _ = manager.apply(&mut effect).await.unwrap();

        // 回滚
        manager.rollback(&mut effect).await.unwrap();
        assert_eq!(effect.status, EffectStatus::RolledBack);
    }

    #[tokio::test]
    async fn test_audit_log() {
        let manager = EffectsManager::new();

        let mut effect = Effect::new(
            "plan_1",
            "trace_1",
            "session_1",
            EffectOperation::Create,
            "task",
            serde_json::json!({"title": "Test"}),
        );

        let _ = manager.apply(&mut effect).await.unwrap();

        let log = manager.get_audit_log(Some("trace_1"), 10).await;
        assert!(!log.is_empty());
        assert_eq!(log[0].trace_id, "trace_1");
    }
}


//! Flow 管理器
//!
//! 负责 Flow 的生命周期管理

use std::sync::Arc;
use std::collections::HashMap;
use tokio::sync::RwLock;

use super::types::{FlowState, FlowStatus, FlowType};
use crate::conversation::types::{IntentV2, SlotValue};
use crate::db::Database;
use crate::error::{AppError, AppResult};

/// Flow 管理器配置
#[derive(Debug, Clone)]
pub struct FlowManagerConfig {
    /// 默认过期时间（分钟）
    pub default_ttl_minutes: i64,
    /// 最大活跃 Flow 数量（每个 Session）
    pub max_active_per_session: usize,
    /// 是否持久化到数据库
    pub persist_to_db: bool,
    /// 清理间隔（秒）
    pub cleanup_interval_seconds: u64,
}

impl Default for FlowManagerConfig {
    fn default() -> Self {
        Self {
            default_ttl_minutes: 10,
            max_active_per_session: 1,
            persist_to_db: true,
            cleanup_interval_seconds: 60,
        }
    }
}

/// Flow 管理器
pub struct FlowManager {
    /// 配置
    config: FlowManagerConfig,
    /// 内存缓存
    flows: RwLock<HashMap<String, FlowState>>,
    /// Session -> Flow ID 索引
    session_flows: RwLock<HashMap<String, Vec<String>>>,
    /// 数据库（可选）
    db: Option<Arc<Database>>,
}

impl FlowManager {
    pub fn new() -> Self {
        Self {
            config: FlowManagerConfig::default(),
            flows: RwLock::new(HashMap::new()),
            session_flows: RwLock::new(HashMap::new()),
            db: None,
        }
    }

    pub fn with_config(config: FlowManagerConfig) -> Self {
        Self {
            config,
            flows: RwLock::new(HashMap::new()),
            session_flows: RwLock::new(HashMap::new()),
            db: None,
        }
    }

    pub fn with_db(mut self, db: Arc<Database>) -> Self {
        self.db = Some(db);
        self
    }

    /// 创建新 Flow
    pub async fn create_flow(
        &self,
        session_id: &str,
        trace_id: &str,
        flow_type: FlowType,
    ) -> AppResult<FlowState> {
        // 检查是否已有活跃 Flow
        if let Some(active) = self.get_active_flow(session_id).await? {
            // 取消旧的
            self.cancel_flow(&active.flow_id).await?;
        }

        let mut flow = FlowState::new(session_id, trace_id, flow_type);
        flow.extend_expiry(self.config.default_ttl_minutes);

        // 保存
        self.save_flow(&flow).await?;

        Ok(flow)
    }

    /// 从意图创建 Flow
    pub async fn create_flow_from_intent(
        &self,
        session_id: &str,
        intent: &IntentV2,
    ) -> AppResult<FlowState> {
        // 检查是否已有活跃 Flow
        if let Some(active) = self.get_active_flow(session_id).await? {
            self.cancel_flow(&active.flow_id).await?;
        }

        let mut flow = FlowState::from_intent(session_id, intent);
        flow.extend_expiry(self.config.default_ttl_minutes);

        self.save_flow(&flow).await?;

        Ok(flow)
    }

    /// P2-1: 创建带 pending_plan 的 Flow（用于 v3 Clarify 续接）
    pub async fn create_pending_plan_flow(
        &self,
        session_id: &str,
        pending_plan_json: &str,
    ) -> AppResult<FlowState> {
        // 检查是否已有活跃 Flow
        if let Some(active) = self.get_active_flow(session_id).await? {
            self.cancel_flow(&active.flow_id).await?;
        }

        let trace_id = uuid::Uuid::new_v4().to_string();
        let mut flow = FlowState::new(session_id, &trace_id, FlowType::Confirmation);
        flow.pending_plan = Some(pending_plan_json.to_string());
        flow.status = FlowStatus::Paused; // 暂停等待用户输入
        flow.extend_expiry(self.config.default_ttl_minutes);

        self.save_flow(&flow).await?;

        tracing::info!(
            "Created pending_plan flow {} for session {}",
            flow.flow_id,
            session_id
        );

        Ok(flow)
    }

    /// 获取 Flow
    pub async fn get_flow(&self, flow_id: &str) -> AppResult<FlowState> {
        let flows = self.flows.read().await;
        flows
            .get(flow_id)
            .cloned()
            .ok_or_else(|| AppError::NotFound(format!("Flow not found: {}", flow_id)))
    }

    /// 获取 Session 的活跃 Flow
    pub async fn get_active_flow(&self, session_id: &str) -> AppResult<Option<FlowState>> {
        let session_flows = self.session_flows.read().await;
        let flows = self.flows.read().await;

        if let Some(flow_ids) = session_flows.get(session_id) {
            for flow_id in flow_ids.iter().rev() {
                if let Some(flow) = flows.get(flow_id) {
                    if flow.is_active() {
                        return Ok(Some(flow.clone()));
                    }
                }
            }
        }

        Ok(None)
    }

    /// 更新 Flow
    pub async fn update_flow(&self, flow: &FlowState) -> AppResult<()> {
        let mut flows = self.flows.write().await;
        flows.insert(flow.flow_id.clone(), flow.clone());

        // 持久化
        if self.config.persist_to_db {
            self.persist_flow(flow).await?;
        }

        Ok(())
    }

    /// 添加槽位到 Flow
    pub async fn add_slot(
        &self,
        flow_id: &str,
        slot_name: &str,
        value: SlotValue,
    ) -> AppResult<FlowState> {
        let mut flow = self.get_flow(flow_id).await?;
        flow.add_slot(slot_name, value);
        self.update_flow(&flow).await?;
        Ok(flow)
    }

    /// 回退 Flow
    pub async fn step_back(&self, flow_id: &str) -> AppResult<FlowState> {
        let mut flow = self.get_flow(flow_id).await?;
        
        if !flow.step_back() {
            return Err(AppError::InvalidState("Cannot step back: no history".to_string()));
        }
        
        self.update_flow(&flow).await?;
        Ok(flow)
    }

    /// 取消 Flow
    pub async fn cancel_flow(&self, flow_id: &str) -> AppResult<()> {
        let mut flow = self.get_flow(flow_id).await?;
        flow.cancel();
        self.update_flow(&flow).await?;
        Ok(())
    }

    /// 完成 Flow
    pub async fn complete_flow(&self, flow_id: &str) -> AppResult<()> {
        let mut flow = self.get_flow(flow_id).await?;
        flow.complete();
        self.update_flow(&flow).await?;
        Ok(())
    }

    /// 标记 Flow 为过期
    pub async fn expire_flow(&self, flow_id: &str) -> AppResult<()> {
        let mut flow = self.get_flow(flow_id).await?;
        flow.expire();
        self.update_flow(&flow).await?;
        Ok(())
    }

    /// 延长 Flow 过期时间
    pub async fn extend_flow(&self, flow_id: &str, minutes: i64) -> AppResult<()> {
        let mut flow = self.get_flow(flow_id).await?;
        flow.extend_expiry(minutes);
        self.update_flow(&flow).await?;
        Ok(())
    }

    /// 增加澄清计数
    pub async fn increment_clarification(&self, flow_id: &str) -> AppResult<bool> {
        let mut flow = self.get_flow(flow_id).await?;
        let within_limit = flow.increment_clarification();
        self.update_flow(&flow).await?;
        Ok(within_limit)
    }

    /// 开始执行
    pub async fn start_execution(&self, flow_id: &str) -> AppResult<()> {
        let mut flow = self.get_flow(flow_id).await?;
        flow.start_execution();
        self.update_flow(&flow).await?;
        Ok(())
    }

    /// 等待确认
    pub async fn await_confirmation(&self, flow_id: &str) -> AppResult<()> {
        let mut flow = self.get_flow(flow_id).await?;
        flow.await_confirmation();
        self.update_flow(&flow).await?;
        Ok(())
    }

    /// 清理过期的 Flows
    pub async fn cleanup_expired(&self) -> AppResult<usize> {
        let mut count = 0;
        let mut flows = self.flows.write().await;
        let mut session_flows = self.session_flows.write().await;

        // 找出过期的
        let expired: Vec<_> = flows
            .iter()
            .filter(|(_, f)| f.is_expired())
            .map(|(id, _)| id.clone())
            .collect();

        // 移除
        for flow_id in &expired {
            if let Some(flow) = flows.remove(flow_id) {
                // 从 session 索引移除
                if let Some(ids) = session_flows.get_mut(&flow.session_id) {
                    ids.retain(|id| id != flow_id);
                }
                count += 1;
            }
        }

        tracing::info!("Cleaned up {} expired flows", count);
        Ok(count)
    }

    /// 获取 Session 的所有 Flows
    pub async fn get_session_flows(&self, session_id: &str) -> Vec<FlowState> {
        let session_flows = self.session_flows.read().await;
        let flows = self.flows.read().await;

        if let Some(flow_ids) = session_flows.get(session_id) {
            flow_ids
                .iter()
                .filter_map(|id| flows.get(id).cloned())
                .collect()
        } else {
            Vec::new()
        }
    }

    /// 统计活跃 Flow 数量
    pub async fn count_active(&self) -> usize {
        let flows = self.flows.read().await;
        flows.values().filter(|f| f.is_active()).count()
    }

    /// 统计各状态的 Flow 数量
    pub async fn status_counts(&self) -> HashMap<String, usize> {
        let flows = self.flows.read().await;
        let mut counts = HashMap::new();

        for flow in flows.values() {
            let status = format!("{:?}", flow.status);
            *counts.entry(status).or_insert(0) += 1;
        }

        counts
    }

    // ========================================================================
    // 私有方法
    // ========================================================================

    /// 保存 Flow（内存 + 索引）
    async fn save_flow(&self, flow: &FlowState) -> AppResult<()> {
        let mut flows = self.flows.write().await;
        let mut session_flows = self.session_flows.write().await;

        // 保存到缓存
        flows.insert(flow.flow_id.clone(), flow.clone());

        // 更新 session 索引
        session_flows
            .entry(flow.session_id.clone())
            .or_insert_with(Vec::new)
            .push(flow.flow_id.clone());

        // 持久化
        if self.config.persist_to_db {
            self.persist_flow(flow).await?;
        }

        Ok(())
    }

    /// 持久化到数据库
    async fn persist_flow(&self, flow: &FlowState) -> AppResult<()> {
        if let Some(db) = &self.db {
            let conn = db.get_conn()?;
            
            let flow_json = serde_json::to_string(flow)
                .map_err(|e| AppError::Internal(format!("Failed to serialize flow: {}", e)))?;

            conn.execute(
                r#"
                INSERT OR REPLACE INTO flows (flow_id, session_id, data, status, created_at, updated_at, expires_at)
                VALUES (?, ?, ?, ?, ?, ?, ?)
                "#,
                rusqlite::params![
                    flow.flow_id,
                    flow.session_id,
                    flow_json,
                    format!("{:?}", flow.status),
                    flow.created_at,
                    flow.updated_at,
                    flow.expires_at,
                ],
            )?;
        }

        Ok(())
    }
}

impl Default for FlowManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_create_flow() {
        let manager = FlowManager::new();

        let flow = manager
            .create_flow("session_1", "trace_1", FlowType::CreateTask)
            .await
            .unwrap();

        assert_eq!(flow.session_id, "session_1");
        assert_eq!(flow.flow_type, FlowType::CreateTask);
        assert!(flow.is_active());
    }

    #[tokio::test]
    async fn test_get_active_flow() {
        let manager = FlowManager::new();

        // 创建 Flow
        let flow = manager
            .create_flow("session_1", "trace_1", FlowType::CreateTask)
            .await
            .unwrap();

        // 获取活跃 Flow
        let active = manager.get_active_flow("session_1").await.unwrap();
        assert!(active.is_some());
        assert_eq!(active.unwrap().flow_id, flow.flow_id);
    }

    #[tokio::test]
    async fn test_cancel_flow() {
        let manager = FlowManager::new();

        let flow = manager
            .create_flow("session_1", "trace_1", FlowType::CreateTask)
            .await
            .unwrap();

        manager.cancel_flow(&flow.flow_id).await.unwrap();

        let cancelled = manager.get_flow(&flow.flow_id).await.unwrap();
        assert_eq!(cancelled.status, FlowStatus::Cancelled);
        assert!(!cancelled.is_active());
    }

    #[tokio::test]
    async fn test_add_slot() {
        let manager = FlowManager::new();
        use crate::conversation::types::SlotSource;

        let flow = manager
            .create_flow("session_1", "trace_1", FlowType::CreateTask)
            .await
            .unwrap();

        let updated = manager
            .add_slot(
                &flow.flow_id,
                "title",
                SlotValue {
                    value: serde_json::Value::String("测试任务".to_string()),
                    confidence: 0.9,
                    source: SlotSource::Extracted,
                },
            )
            .await
            .unwrap();

        assert!(updated.collected_slots.contains_key("title"));
    }

    #[tokio::test]
    async fn test_step_back() {
        let manager = FlowManager::new();
        use crate::conversation::types::SlotSource;

        let flow = manager
            .create_flow("session_1", "trace_1", FlowType::CreateTask)
            .await
            .unwrap();

        // 添加槽位
        manager
            .add_slot(
                &flow.flow_id,
                "title",
                SlotValue {
                    value: serde_json::Value::String("任务".to_string()),
                    confidence: 0.9,
                    source: SlotSource::Extracted,
                },
            )
            .await
            .unwrap();

        // 回退
        let reverted = manager.step_back(&flow.flow_id).await.unwrap();
        assert!(!reverted.collected_slots.contains_key("title"));
    }

    #[tokio::test]
    async fn test_replace_active_flow() {
        let manager = FlowManager::new();

        // 创建第一个 Flow
        let flow1 = manager
            .create_flow("session_1", "trace_1", FlowType::CreateTask)
            .await
            .unwrap();

        // 创建第二个 Flow（应该取消第一个）
        let flow2 = manager
            .create_flow("session_1", "trace_2", FlowType::CreateNote)
            .await
            .unwrap();

        // 检查第一个已被取消
        let old_flow = manager.get_flow(&flow1.flow_id).await.unwrap();
        assert_eq!(old_flow.status, FlowStatus::Cancelled);

        // 检查第二个是活跃的
        let active = manager.get_active_flow("session_1").await.unwrap();
        assert!(active.is_some());
        assert_eq!(active.unwrap().flow_id, flow2.flow_id);
    }
}


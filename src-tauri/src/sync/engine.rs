//! 同步引擎
//!
//! 管理数据同步流程，包括 E2EE 加密传输

use crate::error::{AppError, AppResult};
use super::oplog::{OplogManager, OplogEntry, VectorClock};
use super::conflict::{ConflictResolver, ConflictResolution};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::RwLock;

/// 同步状态
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SyncStatus {
    /// 空闲
    Idle,
    /// 同步中
    Syncing,
    /// 同步成功
    Success,
    /// 同步失败
    Failed,
    /// 离线
    Offline,
}

/// 同步统计
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SyncStats {
    /// 上传条目数
    pub uploaded: usize,
    /// 下载条目数
    pub downloaded: usize,
    /// 冲突数
    pub conflicts: usize,
    /// 最后同步时间
    pub last_sync_at: Option<i64>,
}

/// 同步配置
#[derive(Debug, Clone)]
pub struct SyncConfig {
    /// 服务器 URL
    pub server_url: String,
    /// 设备 ID
    pub device_id: String,
    /// 用户 ID
    pub user_id: String,
    /// 自动同步间隔（秒）
    pub auto_sync_interval: u64,
    /// 是否启用自动同步
    pub auto_sync_enabled: bool,
    /// 同步加密密钥
    pub sync_key: Vec<u8>,
}

impl Default for SyncConfig {
    fn default() -> Self {
        Self {
            server_url: "https://api.hyperassist.app".to_string(),
            device_id: uuid::Uuid::new_v4().to_string(),
            user_id: String::new(),
            auto_sync_interval: 300, // 5 分钟
            auto_sync_enabled: false,
            sync_key: vec![],
        }
    }
}

/// 同步引擎
pub struct SyncEngine {
    config: SyncConfig,
    oplog: Arc<RwLock<OplogManager>>,
    status: Arc<RwLock<SyncStatus>>,
    stats: Arc<RwLock<SyncStats>>,
    conflict_resolver: ConflictResolver,
}

impl SyncEngine {
    /// 创建同步引擎
    pub fn new(config: SyncConfig) -> Self {
        let oplog = OplogManager::new(
            config.device_id.clone(),
            config.sync_key.clone(),
        );

        Self {
            config,
            oplog: Arc::new(RwLock::new(oplog)),
            status: Arc::new(RwLock::new(SyncStatus::Idle)),
            stats: Arc::new(RwLock::new(SyncStats::default())),
            conflict_resolver: ConflictResolver::new(),
        }
    }

    /// 获取当前状态
    pub async fn get_status(&self) -> SyncStatus {
        *self.status.read().await
    }

    /// 获取统计信息
    pub async fn get_stats(&self) -> SyncStats {
        self.stats.read().await.clone()
    }

    /// 执行完整同步
    pub async fn sync(&self) -> AppResult<SyncStats> {
        // 检查是否已在同步
        {
            let mut status = self.status.write().await;
            if *status == SyncStatus::Syncing {
                return Err(AppError::Internal("同步正在进行中".to_string()));
            }
            *status = SyncStatus::Syncing;
        }

        let result = self.do_sync().await;

        // 更新状态
        {
            let mut status = self.status.write().await;
            *status = match &result {
                Ok(_) => SyncStatus::Success,
                Err(_) => SyncStatus::Failed,
            };
        }

        result
    }

    /// 执行同步逻辑
    async fn do_sync(&self) -> AppResult<SyncStats> {
        let mut stats = SyncStats {
            last_sync_at: Some(chrono::Utc::now().timestamp()),
            ..Default::default()
        };

        // 1. 获取本地未同步的操作
        let local_entries = {
            let oplog = self.oplog.read().await;
            oplog.get_unsynced().iter().map(|e| (*e).clone()).collect::<Vec<_>>()
        };

        tracing::info!("Found {} local entries to sync", local_entries.len());

        // 2. 上传本地变更
        if !local_entries.is_empty() {
            let uploaded = self.upload_entries(&local_entries).await?;
            stats.uploaded = uploaded;

            // 标记为已同步
            let entry_ids: Vec<String> = local_entries.iter().map(|e| e.id.clone()).collect();
            let mut oplog = self.oplog.write().await;
            oplog.mark_synced(&entry_ids);
        }

        // 3. 下载远程变更
        let (downloaded, conflicts) = self.download_entries().await?;
        stats.downloaded = downloaded;
        stats.conflicts = conflicts;

        // 4. 更新统计
        {
            let mut s = self.stats.write().await;
            *s = stats.clone();
        }

        tracing::info!(
            "Sync completed: {} uploaded, {} downloaded, {} conflicts",
            stats.uploaded, stats.downloaded, stats.conflicts
        );

        Ok(stats)
    }

    /// 上传本地变更
    async fn upload_entries(&self, entries: &[OplogEntry]) -> AppResult<usize> {
        if self.config.server_url.is_empty() {
            tracing::warn!("Sync server not configured");
            return Ok(0);
        }

        // 构建上传请求
        let request = SyncUploadRequest {
            device_id: self.config.device_id.clone(),
            user_id: self.config.user_id.clone(),
            entries: entries.to_vec(),
        };

        // 发送请求
        let client = reqwest::Client::new();
        let response = client
            .post(format!("{}/sync/upload", self.config.server_url))
            .json(&request)
            .send()
            .await
            .map_err(|e| AppError::Network(format!("Upload failed: {}", e)))?;

        if !response.status().is_success() {
            return Err(AppError::Network(format!(
                "Upload failed with status: {}",
                response.status()
            )));
        }

        Ok(entries.len())
    }

    /// 下载远程变更
    async fn download_entries(&self) -> AppResult<(usize, usize)> {
        if self.config.server_url.is_empty() {
            return Ok((0, 0));
        }

        // 获取最后同步序列号
        let last_seq = {
            let oplog = self.oplog.read().await;
            oplog.get_all().last().map(|e| e.seq).unwrap_or(0)
        };

        // 构建下载请求
        let request = SyncDownloadRequest {
            device_id: self.config.device_id.clone(),
            user_id: self.config.user_id.clone(),
            after_seq: last_seq,
        };

        // 发送请求
        let client = reqwest::Client::new();
        let response = client
            .post(format!("{}/sync/download", self.config.server_url))
            .json(&request)
            .send()
            .await
            .map_err(|e| AppError::Network(format!("Download failed: {}", e)))?;

        if !response.status().is_success() {
            return Err(AppError::Network(format!(
                "Download failed with status: {}",
                response.status()
            )));
        }

        let download_response: SyncDownloadResponse = response
            .json()
            .await
            .map_err(|e| AppError::Network(format!("Parse response failed: {}", e)))?;

        // 处理冲突
        let mut conflict_count = 0;
        for entry in &download_response.entries {
            if self.check_conflict(entry).await? {
                conflict_count += 1;
                self.resolve_conflict(entry).await?;
            }
        }

        Ok((download_response.entries.len(), conflict_count))
    }

    /// 检查是否有冲突
    async fn check_conflict(&self, remote_entry: &OplogEntry) -> AppResult<bool> {
        let oplog = self.oplog.read().await;
        
        // 查找本地是否有对同一对象的操作
        for local_entry in oplog.get_all() {
            if local_entry.object_id == remote_entry.object_id {
                let local_clock = VectorClock::from_json(&local_entry.vector_clock);
                let remote_clock = VectorClock::from_json(&remote_entry.vector_clock);
                
                if local_clock.is_concurrent(&remote_clock) {
                    return Ok(true);
                }
            }
        }
        
        Ok(false)
    }

    /// 解决冲突
    async fn resolve_conflict(&self, remote_entry: &OplogEntry) -> AppResult<()> {
        let resolution = self.conflict_resolver.resolve(
            remote_entry,
            &self.config.device_id,
        );

        match resolution {
            ConflictResolution::AcceptRemote => {
                tracing::info!("Conflict resolved: accepting remote version");
                // TODO: 应用远程变更
            }
            ConflictResolution::AcceptLocal => {
                tracing::info!("Conflict resolved: keeping local version");
                // 保持本地版本不变
            }
            ConflictResolution::Merge => {
                tracing::info!("Conflict resolved: merging");
                // TODO: 实现合并逻辑
            }
            ConflictResolution::Manual => {
                tracing::warn!("Conflict requires manual resolution");
                // TODO: 通知用户
            }
        }

        Ok(())
    }

    /// 启动自动同步
    pub async fn start_auto_sync(&self) {
        if !self.config.auto_sync_enabled {
            return;
        }

        let interval = std::time::Duration::from_secs(self.config.auto_sync_interval);
        let engine = self.clone_for_async();

        tokio::spawn(async move {
            let mut interval_timer = tokio::time::interval(interval);
            loop {
                interval_timer.tick().await;
                if let Err(e) = engine.sync().await {
                    tracing::error!("Auto sync failed: {}", e);
                }
            }
        });
    }

    fn clone_for_async(&self) -> Arc<SyncEngine> {
        // 这里需要 SyncEngine 实现 Clone 或使用 Arc
        // 为简化，返回一个 Arc 包装
        Arc::new(SyncEngine {
            config: self.config.clone(),
            oplog: self.oplog.clone(),
            status: self.status.clone(),
            stats: self.stats.clone(),
            conflict_resolver: ConflictResolver::new(),
        })
    }

    /// 获取 Oplog 管理器
    pub fn oplog(&self) -> Arc<RwLock<OplogManager>> {
        self.oplog.clone()
    }
}

/// 上传请求
#[derive(Debug, Serialize, Deserialize)]
struct SyncUploadRequest {
    device_id: String,
    user_id: String,
    entries: Vec<OplogEntry>,
}

/// 下载请求
#[derive(Debug, Serialize, Deserialize)]
struct SyncDownloadRequest {
    device_id: String,
    user_id: String,
    after_seq: i64,
}

/// 下载响应
#[derive(Debug, Serialize, Deserialize)]
struct SyncDownloadResponse {
    entries: Vec<OplogEntry>,
    has_more: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_sync_engine_status() {
        let config = SyncConfig::default();
        let engine = SyncEngine::new(config);

        assert_eq!(engine.get_status().await, SyncStatus::Idle);
    }
}

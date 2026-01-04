//! 冲突处理
//!
//! 处理同步过程中的数据冲突

use serde::{Deserialize, Serialize};
use super::oplog::{OplogEntry, VectorClock};

/// 冲突解决策略
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConflictStrategy {
    /// 后写者胜出
    LastWriteWins,
    /// 先写者胜出
    FirstWriteWins,
    /// 自动合并
    AutoMerge,
    /// 手动解决
    Manual,
}

impl Default for ConflictStrategy {
    fn default() -> Self {
        Self::LastWriteWins
    }
}

/// 冲突解决结果
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConflictResolution {
    /// 接受远程版本
    AcceptRemote,
    /// 保留本地版本
    AcceptLocal,
    /// 合并两个版本
    Merge,
    /// 需要手动解决
    Manual,
}

/// 冲突信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConflictInfo {
    /// 冲突 ID
    pub id: String,
    /// 对象类型
    pub object_type: String,
    /// 对象 ID
    pub object_id: String,
    /// 本地版本信息
    pub local_entry_id: String,
    /// 远程版本信息
    pub remote_entry_id: String,
    /// 创建时间
    pub created_at: i64,
    /// 是否已解决
    pub resolved: bool,
    /// 解决方式
    pub resolution: Option<ConflictResolution>,
}

/// 冲突解决器
pub struct ConflictResolver {
    strategy: ConflictStrategy,
    pending_conflicts: Vec<ConflictInfo>,
}

impl ConflictResolver {
    pub fn new() -> Self {
        Self {
            strategy: ConflictStrategy::LastWriteWins,
            pending_conflicts: Vec::new(),
        }
    }

    pub fn with_strategy(strategy: ConflictStrategy) -> Self {
        Self {
            strategy,
            pending_conflicts: Vec::new(),
        }
    }

    /// 设置冲突解决策略
    pub fn set_strategy(&mut self, strategy: ConflictStrategy) {
        self.strategy = strategy;
    }

    /// 解决冲突
    pub fn resolve(
        &self,
        remote_entry: &OplogEntry,
        _local_device_id: &str,
    ) -> ConflictResolution {
        match self.strategy {
            ConflictStrategy::LastWriteWins => {
                // 比较时间戳
                // 远程数据总是较新的（因为已经上传），所以通常接受远程
                ConflictResolution::AcceptRemote
            }
            ConflictStrategy::FirstWriteWins => {
                // 保留最先创建的版本
                ConflictResolution::AcceptLocal
            }
            ConflictStrategy::AutoMerge => {
                // 尝试自动合并
                if self.can_auto_merge(remote_entry) {
                    ConflictResolution::Merge
                } else {
                    ConflictResolution::Manual
                }
            }
            ConflictStrategy::Manual => {
                ConflictResolution::Manual
            }
        }
    }

    /// 检查是否可以自动合并
    fn can_auto_merge(&self, entry: &OplogEntry) -> bool {
        // 对于 Create 和 Delete 操作，不能自动合并
        match entry.operation.as_str() {
            "create" | "delete" => false,
            "update" => {
                // TODO: 检查更新的字段是否重叠
                // 如果更新的是不同字段，可以合并
                true
            }
            _ => false,
        }
    }

    /// 记录冲突
    pub fn record_conflict(
        &mut self,
        local_entry: &OplogEntry,
        remote_entry: &OplogEntry,
    ) -> ConflictInfo {
        let conflict = ConflictInfo {
            id: uuid::Uuid::new_v4().to_string(),
            object_type: local_entry.object_type.clone(),
            object_id: local_entry.object_id.clone(),
            local_entry_id: local_entry.id.clone(),
            remote_entry_id: remote_entry.id.clone(),
            created_at: chrono::Utc::now().timestamp(),
            resolved: false,
            resolution: None,
        };

        self.pending_conflicts.push(conflict.clone());
        conflict
    }

    /// 手动解决冲突
    pub fn resolve_manual(
        &mut self,
        conflict_id: &str,
        resolution: ConflictResolution,
    ) -> bool {
        for conflict in &mut self.pending_conflicts {
            if conflict.id == conflict_id {
                conflict.resolved = true;
                conflict.resolution = Some(resolution);
                return true;
            }
        }
        false
    }

    /// 获取待解决的冲突
    pub fn get_pending(&self) -> Vec<&ConflictInfo> {
        self.pending_conflicts.iter()
            .filter(|c| !c.resolved)
            .collect()
    }

    /// 获取所有冲突
    pub fn get_all(&self) -> &[ConflictInfo] {
        &self.pending_conflicts
    }

    /// 清理已解决的冲突
    pub fn cleanup(&mut self) {
        self.pending_conflicts.retain(|c| !c.resolved);
    }

    /// 比较两个条目的向量时钟
    pub fn compare_entries(
        local: &OplogEntry,
        remote: &OplogEntry,
    ) -> std::cmp::Ordering {
        let local_clock = VectorClock::from_json(&local.vector_clock);
        let remote_clock = VectorClock::from_json(&remote.vector_clock);
        local_clock.compare(&remote_clock)
    }

    /// 合并两个 JSON 对象
    pub fn merge_json(
        local: &serde_json::Value,
        remote: &serde_json::Value,
    ) -> serde_json::Value {
        match (local, remote) {
            (serde_json::Value::Object(local_obj), serde_json::Value::Object(remote_obj)) => {
                let mut merged = serde_json::Map::new();
                
                // 添加本地所有字段
                for (key, value) in local_obj {
                    merged.insert(key.clone(), value.clone());
                }
                
                // 用远程字段覆盖（远程优先）
                for (key, value) in remote_obj {
                    merged.insert(key.clone(), value.clone());
                }
                
                serde_json::Value::Object(merged)
            }
            // 非对象类型，远程优先
            _ => remote.clone(),
        }
    }
}

impl Default for ConflictResolver {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_merge_json() {
        let local = serde_json::json!({
            "name": "local",
            "local_field": "value"
        });
        
        let remote = serde_json::json!({
            "name": "remote",
            "remote_field": "value"
        });

        let merged = ConflictResolver::merge_json(&local, &remote);
        
        assert_eq!(merged["name"], "remote"); // 远程优先
        assert_eq!(merged["local_field"], "value");
        assert_eq!(merged["remote_field"], "value");
    }

    #[test]
    fn test_conflict_resolution() {
        let resolver = ConflictResolver::with_strategy(ConflictStrategy::LastWriteWins);
        
        let entry = OplogEntry {
            id: "test".to_string(),
            seq: 1,
            operation: "update".to_string(),
            object_type: "entry".to_string(),
            object_id: "entry-1".to_string(),
            payload_cipher: vec![],
            security_level: 1,
            device_id: "device-1".to_string(),
            vector_clock: "{}".to_string(),
            created_at: chrono::Utc::now().timestamp(),
            synced_at: None,
        };

        let resolution = resolver.resolve(&entry, "device-2");
        assert_eq!(resolution, ConflictResolution::AcceptRemote);
    }
}

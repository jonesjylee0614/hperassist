//! 操作日志 (Oplog)
//!
//! 记录所有数据变更操作，用于同步和冲突检测

use serde::{Deserialize, Serialize};
use crate::error::{AppError, AppResult};
use crate::crypto::{encrypt, decrypt};
use crate::security::SecurityLevel;

/// 操作类型
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OpType {
    /// 创建
    Create,
    /// 更新
    Update,
    /// 删除
    Delete,
    /// 软删除
    SoftDelete,
}

impl OpType {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Create => "create",
            Self::Update => "update",
            Self::Delete => "delete",
            Self::SoftDelete => "soft_delete",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "create" => Some(Self::Create),
            "update" => Some(Self::Update),
            "delete" => Some(Self::Delete),
            "soft_delete" => Some(Self::SoftDelete),
            _ => None,
        }
    }
}

/// 对象类型
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ObjectType {
    Entry,
    Tag,
    Attachment,
    Setting,
}

impl ObjectType {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Entry => "entry",
            Self::Tag => "tag",
            Self::Attachment => "attachment",
            Self::Setting => "setting",
        }
    }
}

/// 操作日志条目
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OplogEntry {
    /// 日志 ID
    pub id: String,
    /// 序列号（本地递增）
    pub seq: i64,
    /// 操作类型
    pub operation: String,
    /// 对象类型
    pub object_type: String,
    /// 对象 ID
    pub object_id: String,
    /// 加密后的载荷
    #[serde(with = "base64_serde")]
    pub payload_cipher: Vec<u8>,
    /// 安全等级
    pub security_level: u8,
    /// 设备 ID
    pub device_id: String,
    /// 向量时钟 (JSON)
    pub vector_clock: String,
    /// 创建时间
    pub created_at: i64,
    /// 同步时间
    pub synced_at: Option<i64>,
}

mod base64_serde {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use base64::Engine;

    pub fn serialize<S>(bytes: &Vec<u8>, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
        encoded.serialize(serializer)
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<Vec<u8>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let encoded = String::deserialize(deserializer)?;
        base64::engine::general_purpose::STANDARD
            .decode(&encoded)
            .map_err(serde::de::Error::custom)
    }
}

/// 向量时钟
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VectorClock {
    clocks: std::collections::HashMap<String, i64>,
}

impl VectorClock {
    pub fn new() -> Self {
        Self {
            clocks: std::collections::HashMap::new(),
        }
    }

    /// 增加指定设备的计数
    pub fn increment(&mut self, device_id: &str) {
        let counter = self.clocks.entry(device_id.to_string()).or_insert(0);
        *counter += 1;
    }

    /// 获取指定设备的计数
    pub fn get(&self, device_id: &str) -> i64 {
        *self.clocks.get(device_id).unwrap_or(&0)
    }

    /// 合并两个向量时钟
    pub fn merge(&mut self, other: &VectorClock) {
        for (device_id, &count) in &other.clocks {
            let current = self.clocks.entry(device_id.clone()).or_insert(0);
            *current = (*current).max(count);
        }
    }

    /// 比较两个向量时钟
    pub fn compare(&self, other: &VectorClock) -> std::cmp::Ordering {
        let mut self_greater = false;
        let mut other_greater = false;

        // 检查 self 中的所有条目
        for (device_id, &count) in &self.clocks {
            let other_count = other.get(device_id);
            if count > other_count {
                self_greater = true;
            } else if count < other_count {
                other_greater = true;
            }
        }

        // 检查 other 中 self 没有的条目
        for (device_id, &count) in &other.clocks {
            if !self.clocks.contains_key(device_id) && count > 0 {
                other_greater = true;
            }
        }

        if self_greater && other_greater {
            std::cmp::Ordering::Equal // 并发修改
        } else if self_greater {
            std::cmp::Ordering::Greater
        } else if other_greater {
            std::cmp::Ordering::Less
        } else {
            std::cmp::Ordering::Equal
        }
    }

    /// 是否并发（存在冲突）
    pub fn is_concurrent(&self, other: &VectorClock) -> bool {
        let mut self_greater = false;
        let mut other_greater = false;

        for (device_id, &count) in &self.clocks {
            let other_count = other.get(device_id);
            if count > other_count {
                self_greater = true;
            } else if count < other_count {
                other_greater = true;
            }
        }

        for (device_id, &count) in &other.clocks {
            if !self.clocks.contains_key(device_id) && count > 0 {
                other_greater = true;
            }
        }

        self_greater && other_greater
    }

    /// 序列化为 JSON
    pub fn to_json(&self) -> String {
        serde_json::to_string(&self.clocks).unwrap_or_default()
    }

    /// 从 JSON 反序列化
    pub fn from_json(json: &str) -> Self {
        let clocks = serde_json::from_str(json).unwrap_or_default();
        Self { clocks }
    }
}

/// Oplog 管理器
pub struct OplogManager {
    device_id: String,
    encryption_key: Vec<u8>,
    current_seq: i64,
    entries: Vec<OplogEntry>,
}

impl OplogManager {
    /// 创建 Oplog 管理器
    pub fn new(device_id: String, encryption_key: Vec<u8>) -> Self {
        Self {
            device_id,
            encryption_key,
            current_seq: 0,
            entries: Vec::new(),
        }
    }

    /// 记录操作
    pub fn record(
        &mut self,
        op_type: OpType,
        object_type: ObjectType,
        object_id: &str,
        payload: &serde_json::Value,
        security_level: SecurityLevel,
    ) -> AppResult<OplogEntry> {
        // 检查安全等级是否允许同步
        if !security_level.allow_sync() {
            return Err(AppError::PolicyDenied(
                "此安全等级的数据不允许同步".to_string()
            ));
        }

        // 加密载荷
        let payload_json = serde_json::to_vec(payload)
            .map_err(|e| AppError::Internal(format!("JSON serialization failed: {}", e)))?;
        let payload_cipher = encrypt(&self.encryption_key, &payload_json)?;

        // 创建向量时钟
        let mut vector_clock = VectorClock::new();
        vector_clock.increment(&self.device_id);

        self.current_seq += 1;

        let entry = OplogEntry {
            id: uuid::Uuid::new_v4().to_string(),
            seq: self.current_seq,
            operation: op_type.as_str().to_string(),
            object_type: object_type.as_str().to_string(),
            object_id: object_id.to_string(),
            payload_cipher,
            security_level: security_level.as_u8(),
            device_id: self.device_id.clone(),
            vector_clock: vector_clock.to_json(),
            created_at: chrono::Utc::now().timestamp(),
            synced_at: None,
        };

        self.entries.push(entry.clone());
        Ok(entry)
    }

    /// 解密载荷
    pub fn decrypt_payload(&self, entry: &OplogEntry) -> AppResult<serde_json::Value> {
        let plaintext = decrypt(&self.encryption_key, &entry.payload_cipher)?;
        serde_json::from_slice(&plaintext)
            .map_err(|e| AppError::Internal(format!("JSON deserialization failed: {}", e)))
    }

    /// 获取未同步的日志
    pub fn get_unsynced(&self) -> Vec<&OplogEntry> {
        self.entries.iter()
            .filter(|e| e.synced_at.is_none())
            .collect()
    }

    /// 标记为已同步
    pub fn mark_synced(&mut self, entry_ids: &[String]) {
        let now = chrono::Utc::now().timestamp();
        for entry in &mut self.entries {
            if entry_ids.contains(&entry.id) {
                entry.synced_at = Some(now);
            }
        }
    }

    /// 获取所有日志
    pub fn get_all(&self) -> &[OplogEntry] {
        &self.entries
    }

    /// 获取指定序列号之后的日志
    pub fn get_after_seq(&self, seq: i64) -> Vec<&OplogEntry> {
        self.entries.iter()
            .filter(|e| e.seq > seq)
            .collect()
    }

    /// 清理已同步的旧日志
    pub fn cleanup(&mut self, max_age_days: i64) {
        let cutoff = chrono::Utc::now().timestamp() - max_age_days * 24 * 3600;
        self.entries.retain(|e| {
            e.synced_at.is_none() || e.created_at > cutoff
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_vector_clock() {
        let mut clock1 = VectorClock::new();
        clock1.increment("device-1");
        clock1.increment("device-1");

        let mut clock2 = VectorClock::new();
        clock2.increment("device-2");

        assert!(clock1.is_concurrent(&clock2));

        clock2.merge(&clock1);
        assert!(!clock1.is_concurrent(&clock2));
        assert_eq!(clock2.get("device-1"), 2);
        assert_eq!(clock2.get("device-2"), 1);
    }

    #[test]
    fn test_oplog_record() {
        let key = vec![0u8; 32];
        let mut manager = OplogManager::new("device-1".to_string(), key);

        let payload = serde_json::json!({ "content": "test" });
        let entry = manager.record(
            OpType::Create,
            ObjectType::Entry,
            "entry-1",
            &payload,
            SecurityLevel::Personal,
        ).unwrap();

        assert_eq!(entry.operation, "create");
        assert_eq!(entry.object_id, "entry-1");
        assert!(entry.synced_at.is_none());

        let decrypted = manager.decrypt_payload(&entry).unwrap();
        assert_eq!(decrypted["content"], "test");
    }
}

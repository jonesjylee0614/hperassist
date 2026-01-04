//! 同步服务端客户端

use crate::error::AppResult;

/// 同步客户端
pub struct SyncClient {
    endpoint: String,
}

impl SyncClient {
    pub fn new(endpoint: &str) -> Self {
        Self {
            endpoint: endpoint.to_string(),
        }
    }

    /// 推送 oplog
    pub async fn push_oplog(&self, _entries: &[super::oplog::OplogEntry]) -> AppResult<()> {
        // TODO: 实现
        Ok(())
    }

    /// 拉取 oplog
    pub async fn pull_oplog(&self, _since_seq: i64) -> AppResult<Vec<super::oplog::OplogEntry>> {
        // TODO: 实现
        Ok(vec![])
    }
}


//! 内容寻址 Blob 存储

use sha2::{Sha256, Digest};
use std::path::PathBuf;
use crate::error::AppResult;

/// Blob 存储
pub struct BlobStore {
    base_path: PathBuf,
}

impl BlobStore {
    pub fn new(base_path: PathBuf) -> Self {
        Self { base_path }
    }

    /// 计算内容哈希
    pub fn hash(data: &[u8]) -> String {
        let mut hasher = Sha256::new();
        hasher.update(data);
        hex::encode(hasher.finalize())
    }

    /// 存储 blob
    pub fn store(&self, data: &[u8]) -> AppResult<String> {
        let hash = Self::hash(data);
        let path = self.get_path(&hash);
        
        // 创建目录
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        
        // 写入文件
        std::fs::write(&path, data)?;
        
        Ok(hash)
    }

    /// 读取 blob
    pub fn read(&self, hash: &str) -> AppResult<Vec<u8>> {
        let path = self.get_path(hash);
        let data = std::fs::read(path)?;
        Ok(data)
    }

    /// 检查 blob 是否存在
    pub fn exists(&self, hash: &str) -> bool {
        self.get_path(hash).exists()
    }

    fn get_path(&self, hash: &str) -> PathBuf {
        // blobs/aa/bb/<hash>
        let prefix1 = &hash[0..2];
        let prefix2 = &hash[2..4];
        self.base_path.join("blobs").join(prefix1).join(prefix2).join(hash)
    }
}


//! Entry 级密钥派生
//! 
//! 使用 HKDF 从 DEK 派生每条 Entry 的独立密钥

use hkdf::Hkdf;
use sha2::Sha256;
use crate::error::{AppError, AppResult};

/// Entry 密钥派生器
pub struct EntryKeyDeriver;

impl EntryKeyDeriver {
    /// 为指定 Entry 派生密钥
    pub fn derive(dek: &[u8], entry_id: &str) -> AppResult<Vec<u8>> {
        let info = format!("hyper_assist_entry_{}", entry_id);
        let hk = Hkdf::<Sha256>::new(None, dek);
        
        let mut key = vec![0u8; 32];
        hk.expand(info.as_bytes(), &mut key)
            .map_err(|_| AppError::Crypto("Failed to derive entry key".to_string()))?;
        
        Ok(key)
    }
}


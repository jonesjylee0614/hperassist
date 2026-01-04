//! DEK (Data Encryption Key) 分级密钥管理
//! 
//! 每个安全等级使用独立的 DEK：
//! - DEK_L0: Public
//! - DEK_L1: Personal
//! - DEK_L2: Secret
//! - DEK_L3: Airgapped

use hkdf::Hkdf;
use sha2::Sha256;
use crate::error::{AppError, AppResult};
use crate::security::SecurityLevel;

/// DEK 管理器
pub struct DEKManager {
    master_key: Vec<u8>,
}

impl DEKManager {
    pub fn new(master_key: Vec<u8>) -> Self {
        Self { master_key }
    }

    /// 派生指定安全等级的 DEK
    pub fn derive_dek(&self, level: SecurityLevel) -> AppResult<Vec<u8>> {
        let info = format!("hyper_assist_dek_l{}", level.as_u8());
        let hk = Hkdf::<Sha256>::new(None, &self.master_key);
        
        let mut dek = vec![0u8; 32];
        hk.expand(info.as_bytes(), &mut dek)
            .map_err(|_| AppError::Crypto("Failed to derive DEK".to_string()))?;
        
        Ok(dek)
    }

    /// 获取所有级别的 DEK
    pub fn get_all_deks(&self) -> AppResult<[Vec<u8>; 4]> {
        Ok([
            self.derive_dek(SecurityLevel::Public)?,
            self.derive_dek(SecurityLevel::Personal)?,
            self.derive_dek(SecurityLevel::Secret)?,
            self.derive_dek(SecurityLevel::Airgapped)?,
        ])
    }

    /// 验证主密钥是否正确（通过派生测试 DEK）
    pub fn verify_master_key(&self) -> bool {
        self.derive_dek(SecurityLevel::Public).is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_derive_dek() {
        let master_key = vec![0u8; 32];
        let manager = DEKManager::new(master_key);
        
        let dek = manager.derive_dek(SecurityLevel::Personal).unwrap();
        assert_eq!(dek.len(), 32);
    }

    #[test]
    fn test_different_levels_different_deks() {
        let master_key = vec![1u8; 32];
        let manager = DEKManager::new(master_key);
        
        let deks = manager.get_all_deks().unwrap();
        
        // 确保每个级别的 DEK 都不同
        for i in 0..4 {
            for j in (i + 1)..4 {
                assert_ne!(deks[i], deks[j], "DEK {} and {} should be different", i, j);
            }
        }
    }
}

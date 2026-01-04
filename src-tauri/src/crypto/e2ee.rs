//! 端到端加密
//! 
//! 用于同步时的加密，确保服务端无法解密

use crate::error::AppResult;

/// E2EE 加密器
pub struct E2EECrypto;

impl E2EECrypto {
    /// 为同步加密数据
    pub fn encrypt_for_sync(key: &[u8], data: &[u8]) -> AppResult<Vec<u8>> {
        super::encrypt(key, data)
    }

    /// 解密同步数据
    pub fn decrypt_from_sync(key: &[u8], encrypted: &[u8]) -> AppResult<Vec<u8>> {
        super::decrypt(key, encrypted)
    }
}


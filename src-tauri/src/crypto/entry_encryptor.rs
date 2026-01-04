//! Entry 内容加密器
//!
//! 提供对 Entry 内容的加密和解密功能

use crate::error::{AppError, AppResult};
use crate::security::SecurityLevel;
use super::{encrypt, decrypt};
use super::dek::DEKManager;
use super::entry_key::EntryKeyDeriver;
use serde::{Deserialize, Serialize};

/// 加密后的 Entry 内容
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EncryptedContent {
    /// 加密后的数据 (base64 编码)
    pub ciphertext: String,
    /// 安全等级
    pub level: u8,
    /// 版本号（用于密钥轮换）
    pub version: u8,
}

/// Entry 加密器
pub struct EntryEncryptor {
    dek_manager: DEKManager,
}

impl EntryEncryptor {
    /// 创建加密器
    pub fn new(master_key: Vec<u8>) -> Self {
        Self {
            dek_manager: DEKManager::new(master_key),
        }
    }

    /// 加密 Entry 内容
    pub fn encrypt_entry(
        &self,
        entry_id: &str,
        content: &str,
        level: SecurityLevel,
    ) -> AppResult<EncryptedContent> {
        // 1. 获取该等级的 DEK
        let dek = self.dek_manager.derive_dek(level)?;
        
        // 2. 为该 Entry 派生独立密钥
        let entry_key = EntryKeyDeriver::derive(&dek, entry_id)?;
        
        // 3. 加密内容
        let ciphertext_bytes = encrypt(&entry_key, content.as_bytes())?;
        
        // 4. Base64 编码
        let ciphertext = base64::Engine::encode(
            &base64::engine::general_purpose::STANDARD,
            &ciphertext_bytes,
        );

        Ok(EncryptedContent {
            ciphertext,
            level: level.as_u8(),
            version: 1,
        })
    }

    /// 解密 Entry 内容
    pub fn decrypt_entry(
        &self,
        entry_id: &str,
        encrypted: &EncryptedContent,
    ) -> AppResult<String> {
        // 1. 确定安全等级
        let level = SecurityLevel::from_u8(encrypted.level)
            .ok_or_else(|| AppError::Crypto("Invalid security level".to_string()))?;
        
        // 2. 获取该等级的 DEK
        let dek = self.dek_manager.derive_dek(level)?;
        
        // 3. 为该 Entry 派生独立密钥
        let entry_key = EntryKeyDeriver::derive(&dek, entry_id)?;
        
        // 4. Base64 解码
        let ciphertext_bytes = base64::Engine::decode(
            &base64::engine::general_purpose::STANDARD,
            &encrypted.ciphertext,
        ).map_err(|e| AppError::Crypto(format!("Base64 decode error: {}", e)))?;
        
        // 5. 解密
        let plaintext_bytes = decrypt(&entry_key, &ciphertext_bytes)?;
        
        // 6. 转换为字符串
        String::from_utf8(plaintext_bytes)
            .map_err(|e| AppError::Crypto(format!("UTF-8 decode error: {}", e)))
    }

    /// 重新加密（用于安全等级变更）
    pub fn re_encrypt(
        &self,
        entry_id: &str,
        encrypted: &EncryptedContent,
        new_level: SecurityLevel,
    ) -> AppResult<EncryptedContent> {
        // 1. 先解密
        let plaintext = self.decrypt_entry(entry_id, encrypted)?;
        
        // 2. 用新等级重新加密
        self.encrypt_entry(entry_id, &plaintext, new_level)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_encrypt_decrypt() {
        let master_key = vec![42u8; 32];
        let encryptor = EntryEncryptor::new(master_key);
        
        let entry_id = "test-entry-123";
        let content = "这是一条测试消息";
        let level = SecurityLevel::Personal;
        
        // 加密
        let encrypted = encryptor.encrypt_entry(entry_id, content, level).unwrap();
        assert_eq!(encrypted.level, 1);
        assert!(!encrypted.ciphertext.is_empty());
        
        // 解密
        let decrypted = encryptor.decrypt_entry(entry_id, &encrypted).unwrap();
        assert_eq!(decrypted, content);
    }

    #[test]
    fn test_different_entries_different_ciphertext() {
        let master_key = vec![42u8; 32];
        let encryptor = EntryEncryptor::new(master_key);
        
        let content = "相同的内容";
        let level = SecurityLevel::Personal;
        
        let encrypted1 = encryptor.encrypt_entry("entry-1", content, level).unwrap();
        let encrypted2 = encryptor.encrypt_entry("entry-2", content, level).unwrap();
        
        // 不同的 Entry 即使内容相同，加密结果也应该不同
        assert_ne!(encrypted1.ciphertext, encrypted2.ciphertext);
    }

    #[test]
    fn test_re_encrypt() {
        let master_key = vec![42u8; 32];
        let encryptor = EntryEncryptor::new(master_key);
        
        let entry_id = "test-entry";
        let content = "机密信息";
        
        // 先用 Personal 等级加密
        let encrypted = encryptor
            .encrypt_entry(entry_id, content, SecurityLevel::Personal)
            .unwrap();
        
        // 升级到 Secret 等级
        let re_encrypted = encryptor
            .re_encrypt(entry_id, &encrypted, SecurityLevel::Secret)
            .unwrap();
        
        assert_eq!(re_encrypted.level, 2);
        
        // 验证内容正确
        let decrypted = encryptor.decrypt_entry(entry_id, &re_encrypted).unwrap();
        assert_eq!(decrypted, content);
    }
}


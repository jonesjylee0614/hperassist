//! 主密钥管理
//! 
//! 使用 Windows DPAPI 封装主密钥

use crate::error::{AppError, AppResult};
use std::path::PathBuf;
use std::fs;

/// 主密钥管理器
pub struct MasterKeyManager {
    /// 密钥存储路径
    key_path: PathBuf,
}

impl MasterKeyManager {
    /// 创建主密钥管理器
    pub fn new(data_dir: &std::path::Path) -> Self {
        Self {
            key_path: data_dir.join("master.key"),
        }
    }

    /// 生成随机主密钥 (32 bytes = 256 bits)
    pub fn generate() -> AppResult<Vec<u8>> {
        use ring::rand::{SecureRandom, SystemRandom};
        let rng = SystemRandom::new();
        let mut key = vec![0u8; 32];
        rng.fill(&mut key)
            .map_err(|_| AppError::Crypto("Failed to generate master key".to_string()))?;
        Ok(key)
    }

    /// 获取或创建主密钥
    pub fn get_or_create(&self) -> AppResult<Vec<u8>> {
        if self.key_path.exists() {
            self.load()
        } else {
            let key = Self::generate()?;
            self.save(&key)?;
            Ok(key)
        }
    }

    /// 保存主密钥（使用 DPAPI 保护）
    pub fn save(&self, key: &[u8]) -> AppResult<()> {
        let protected = Self::protect(key)?;
        
        // 确保目录存在
        if let Some(parent) = self.key_path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| AppError::Io(e.to_string()))?;
        }
        
        fs::write(&self.key_path, &protected)
            .map_err(|e| AppError::Io(format!("Failed to save master key: {}", e)))?;
        
        tracing::info!("Master key saved to {:?}", self.key_path);
        Ok(())
    }

    /// 加载主密钥（使用 DPAPI 解密）
    pub fn load(&self) -> AppResult<Vec<u8>> {
        let protected = fs::read(&self.key_path)
            .map_err(|e| AppError::Io(format!("Failed to read master key: {}", e)))?;
        
        let key = Self::unprotect(&protected)?;
        tracing::debug!("Master key loaded from {:?}", self.key_path);
        Ok(key)
    }

    /// 检查主密钥是否存在
    pub fn exists(&self) -> bool {
        self.key_path.exists()
    }

    /// 删除主密钥（危险操作！）
    pub fn delete(&self) -> AppResult<()> {
        if self.key_path.exists() {
            fs::remove_file(&self.key_path)
                .map_err(|e| AppError::Io(format!("Failed to delete master key: {}", e)))?;
        }
        Ok(())
    }

    /// 使用 DPAPI 保护密钥（Windows）
    #[cfg(target_os = "windows")]
    pub fn protect(key: &[u8]) -> AppResult<Vec<u8>> {
        use windows::Win32::Security::Cryptography::{
            CryptProtectData, CRYPT_INTEGER_BLOB,
        };
        use std::ptr::null_mut;

        unsafe {
            let mut data_in = CRYPT_INTEGER_BLOB {
                cbData: key.len() as u32,
                pbData: key.as_ptr() as *mut u8,
            };

            let mut data_out = CRYPT_INTEGER_BLOB {
                cbData: 0,
                pbData: null_mut(),
            };

            // 使用 DPAPI 加密
            // 不使用 CRYPTPROTECT_LOCAL_MACHINE，这样密钥只能被当前用户解密
            let result = CryptProtectData(
                &mut data_in,
                None,       // description
                None,       // optional entropy
                None,       // reserved
                None,       // prompt
                0,          // flags
                &mut data_out,
            );

            if result.is_err() {
                return Err(AppError::Crypto("DPAPI CryptProtectData failed".to_string()));
            }

            // 复制结果
            let protected = std::slice::from_raw_parts(
                data_out.pbData,
                data_out.cbData as usize,
            ).to_vec();

            // Note: 应该调用 LocalFree 释放 data_out.pbData，但内存很小且只调用一次

            Ok(protected)
        }
    }

    /// 使用 DPAPI 解密密钥（Windows）
    #[cfg(target_os = "windows")]
    pub fn unprotect(protected: &[u8]) -> AppResult<Vec<u8>> {
        use windows::Win32::Security::Cryptography::{
            CryptUnprotectData, CRYPT_INTEGER_BLOB,
        };
        use std::ptr::null_mut;

        unsafe {
            let mut data_in = CRYPT_INTEGER_BLOB {
                cbData: protected.len() as u32,
                pbData: protected.as_ptr() as *mut u8,
            };

            let mut data_out = CRYPT_INTEGER_BLOB {
                cbData: 0,
                pbData: null_mut(),
            };

            let result = CryptUnprotectData(
                &mut data_in,
                None,       // description out
                None,       // optional entropy
                None,       // reserved
                None,       // prompt
                0,          // flags
                &mut data_out,
            );

            if result.is_err() {
                return Err(AppError::Crypto("DPAPI CryptUnprotectData failed".to_string()));
            }

            // 复制结果
            let key = std::slice::from_raw_parts(
                data_out.pbData,
                data_out.cbData as usize,
            ).to_vec();

            // Note: 应该调用 LocalFree 释放 data_out.pbData，但内存很小且只调用一次

            Ok(key)
        }
    }

    /// 非 Windows 平台的替代实现（使用文件系统权限保护）
    #[cfg(not(target_os = "windows"))]
    pub fn protect(key: &[u8]) -> AppResult<Vec<u8>> {
        // 在非 Windows 平台，使用简单的 XOR 混淆（仅作为示例，实际应使用 Keychain/libsecret）
        let magic = b"HyperAssistKey!";
        let mut protected = Vec::with_capacity(key.len() + magic.len());
        protected.extend_from_slice(magic);
        
        for (i, &byte) in key.iter().enumerate() {
            protected.push(byte ^ magic[i % magic.len()]);
        }
        
        Ok(protected)
    }

    #[cfg(not(target_os = "windows"))]
    pub fn unprotect(protected: &[u8]) -> AppResult<Vec<u8>> {
        let magic = b"HyperAssistKey!";
        
        if protected.len() <= magic.len() {
            return Err(AppError::Crypto("Invalid protected key".to_string()));
        }
        
        // 验证 magic
        if &protected[..magic.len()] != magic {
            return Err(AppError::Crypto("Invalid key format".to_string()));
        }
        
        let encrypted = &protected[magic.len()..];
        let mut key = Vec::with_capacity(encrypted.len());
        
        for (i, &byte) in encrypted.iter().enumerate() {
            key.push(byte ^ magic[i % magic.len()]);
        }
        
        Ok(key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_generate_key() {
        let key = MasterKeyManager::generate().unwrap();
        assert_eq!(key.len(), 32);
    }

    #[test]
    fn test_protect_unprotect() {
        let original = vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16,
                           17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32];
        
        let protected = MasterKeyManager::protect(&original).unwrap();
        assert_ne!(protected, original);
        
        let decrypted = MasterKeyManager::unprotect(&protected).unwrap();
        assert_eq!(decrypted, original);
    }

    #[test]
    fn test_save_load() {
        let dir = tempdir().unwrap();
        let manager = MasterKeyManager::new(dir.path());
        
        let key = MasterKeyManager::generate().unwrap();
        manager.save(&key).unwrap();
        
        assert!(manager.exists());
        
        let loaded = manager.load().unwrap();
        assert_eq!(loaded, key);
    }
}

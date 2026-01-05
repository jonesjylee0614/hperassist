//! 加密模块
//! 
//! 负责所有加密操作，包括：
//! - 主密钥管理（DPAPI/TPM）
//! - DEK 分级密钥
//! - Entry 级密钥派生（HKDF）
//! - Entry 内容加密
//! - 端到端加密
//!
//! 注意：部分功能尚未完全集成

#![allow(dead_code)]

pub mod master_key;
pub mod dek;
pub mod entry_key;
pub mod entry_encryptor;
pub mod e2ee;


use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_256_GCM};
use ring::rand::{SecureRandom, SystemRandom};
use crate::error::{AppError, AppResult};

/// 加密数据
pub fn encrypt(key: &[u8], plaintext: &[u8]) -> AppResult<Vec<u8>> {
    let rng = SystemRandom::new();
    let mut nonce_bytes = [0u8; 12];
    rng.fill(&mut nonce_bytes)
        .map_err(|_| AppError::Crypto("Failed to generate nonce".to_string()))?;
    
    let unbound_key = UnboundKey::new(&AES_256_GCM, key)
        .map_err(|_| AppError::Crypto("Invalid key".to_string()))?;
    let key = LessSafeKey::new(unbound_key);
    
    let nonce = Nonce::assume_unique_for_key(nonce_bytes);
    let mut in_out = plaintext.to_vec();
    
    key.seal_in_place_append_tag(nonce, Aad::empty(), &mut in_out)
        .map_err(|_| AppError::Crypto("Encryption failed".to_string()))?;
    
    // 返回 nonce + ciphertext
    let mut result = nonce_bytes.to_vec();
    result.extend(in_out);
    Ok(result)
}

/// 解密数据
pub fn decrypt(key: &[u8], ciphertext: &[u8]) -> AppResult<Vec<u8>> {
    if ciphertext.len() < 12 {
        return Err(AppError::Crypto("Ciphertext too short".to_string()));
    }
    
    let (nonce_bytes, encrypted) = ciphertext.split_at(12);
    let nonce_array: [u8; 12] = nonce_bytes.try_into()
        .map_err(|_| AppError::Crypto("Invalid nonce".to_string()))?;
    
    let unbound_key = UnboundKey::new(&AES_256_GCM, key)
        .map_err(|_| AppError::Crypto("Invalid key".to_string()))?;
    let key = LessSafeKey::new(unbound_key);
    
    let nonce = Nonce::assume_unique_for_key(nonce_array);
    let mut in_out = encrypted.to_vec();
    
    let plaintext = key.open_in_place(nonce, Aad::empty(), &mut in_out)
        .map_err(|_| AppError::Crypto("Decryption failed".to_string()))?;
    
    Ok(plaintext.to_vec())
}


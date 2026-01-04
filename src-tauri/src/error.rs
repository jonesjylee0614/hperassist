//! 错误类型定义

use thiserror::Error;

#[derive(Error, Debug)]
pub enum AppError {
    #[error("数据库错误: {0}")]
    Database(#[from] rusqlite::Error),

    #[error("IO 错误: {0}")]
    IoError(#[from] std::io::Error),

    #[error("IO 错误: {0}")]
    Io(String),

    #[error("序列化错误: {0}")]
    Serialization(#[from] serde_json::Error),

    #[error("加密错误: {0}")]
    Crypto(String),

    #[error("策略拒绝: {0}")]
    PolicyDenied(String),

    #[error("未找到: {0}")]
    NotFound(String),

    #[error("无效参数: {0}")]
    InvalidArgument(String),

    #[error("验证错误: {0}")]
    Validation(String),

    #[error("网络错误: {0}")]
    Network(String),

    #[error("LLM 错误: {0}")]
    LLM(String),

    #[error("HTTP 错误: {0}")]
    Http(#[from] reqwest::Error),

    #[error("数据库未解锁")]
    DatabaseLocked,

    #[error("内部错误: {0}")]
    Internal(String),

    #[error("无效状态: {0}")]
    InvalidState(String),

    #[error("无效输入: {0}")]
    InvalidInput(String),

    #[error("需要确认: {0}")]
    ConfirmationRequired(String),
}

// 实现 serde::Serialize 以便通过 Tauri 返回
impl serde::Serialize for AppError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(&self.to_string())
    }
}

pub type AppResult<T> = Result<T, AppError>;


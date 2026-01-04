//! LLM 统一网关

use crate::security::SecurityLevel;

pub struct LLMGateway;

impl LLMGateway {
    /// 根据安全级别选择合适的 LLM
    pub fn select_provider(security_level: SecurityLevel, prefer_local: bool) -> &'static str {
        match security_level {
            SecurityLevel::Airgapped | SecurityLevel::Secret => "local",
            SecurityLevel::Personal if prefer_local => "local",
            _ => "cloud",
        }
    }

    /// 裁剪上下文（移除敏感信息）
    pub fn sanitize_context(content: &str, security_level: SecurityLevel) -> String {
        match security_level {
            SecurityLevel::Public => content.to_string(),
            SecurityLevel::Personal => {
                // TODO: 移除可能的敏感信息
                content.to_string()
            }
            _ => "[内容已隐藏]".to_string(),
        }
    }
}


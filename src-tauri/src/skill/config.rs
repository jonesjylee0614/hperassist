//! Skill 系统配置
//!
//! 定义 Skill 系统的配置结构和默认值

use serde::{Deserialize, Serialize};

use super::types::RiskLevel;
use super::mcp::MCPServerConfig;

/// Skill 系统配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillConfig {
    /// 意图识别配置
    pub intent_recognition: IntentRecognitionConfig,
    
    /// 注册表配置
    pub registry: RegistryConfig,
    
    /// MCP 配置
    pub mcp: MCPConfig,
    
    /// 安全配置
    pub security: SecurityConfig,
    
    /// Trace 配置
    pub trace: TraceConfig,
}

impl Default for SkillConfig {
    fn default() -> Self {
        Self {
            intent_recognition: IntentRecognitionConfig::default(),
            registry: RegistryConfig::default(),
            mcp: MCPConfig::default(),
            security: SecurityConfig::default(),
            trace: TraceConfig::default(),
        }
    }
}

/// 意图识别配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntentRecognitionConfig {
    /// 默认模型层级
    pub default_model_tier: ModelTier,
    
    /// 是否启用动态模型选择
    pub dynamic_model_selection: bool,
    
    /// 候选检索数量
    pub candidate_top_k: usize,
    
    /// 参数修复最大重试次数
    pub max_repair_attempts: u32,
    
    /// 最小置信度阈值
    pub min_confidence_threshold: f32,
}

impl Default for IntentRecognitionConfig {
    fn default() -> Self {
        Self {
            default_model_tier: ModelTier::Intermediate,
            dynamic_model_selection: true,
            candidate_top_k: 10,
            max_repair_attempts: 3,
            min_confidence_threshold: 0.5,
        }
    }
}

/// 模型层级
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ModelTier {
    /// 初级模型（快速，简单任务）
    Junior,
    /// 中级模型（平衡）
    Intermediate,
    /// 高级模型（复杂任务）
    Advanced,
}

impl Default for ModelTier {
    fn default() -> Self {
        Self::Intermediate
    }
}

/// 注册表配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegistryConfig {
    /// 内置 Skills 路径
    pub builtin_skills_path: String,
    
    /// Schema 缓存大小
    pub schema_cache_size: usize,
    
    /// 是否自动注册内置 Skills
    pub auto_register_builtin: bool,
}

impl Default for RegistryConfig {
    fn default() -> Self {
        Self {
            builtin_skills_path: "skills/builtin".to_string(),
            schema_cache_size: 100,
            auto_register_builtin: true,
        }
    }
}

/// MCP 配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MCPConfig {
    /// MCP 集成开关
    pub enabled: bool,
    
    /// 自动同步间隔（秒）
    pub auto_sync_interval: u64,
    
    /// 默认风险等级
    pub default_risk_level: RiskLevel,
    
    /// 描述最大长度
    pub max_description_length: usize,
    
    /// 连接超时（毫秒）
    pub connection_timeout_ms: u64,
    
    /// 服务器列表
    pub servers: Vec<MCPServerConfig>,
}

impl Default for MCPConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            auto_sync_interval: 300,
            default_risk_level: RiskLevel::R2,
            max_description_length: 500,
            connection_timeout_ms: 10000,
            servers: Vec::new(),
        }
    }
}

/// 安全配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SecurityConfig {
    /// R2+ 操作需要确认
    pub require_confirmation_for_r2: bool,
    
    /// 审计日志保留天数
    pub audit_log_retention_days: u32,
    
    /// 敏感字段列表
    pub sensitive_fields: Vec<String>,
    
    /// 是否启用策略检查
    pub policy_check_enabled: bool,
}

impl Default for SecurityConfig {
    fn default() -> Self {
        Self {
            require_confirmation_for_r2: true,
            audit_log_retention_days: 90,
            sensitive_fields: vec![
                "password".to_string(),
                "token".to_string(),
                "key".to_string(),
                "secret".to_string(),
                "credential".to_string(),
                "api_key".to_string(),
            ],
            policy_check_enabled: true,
        }
    }
}

/// Trace 配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TraceConfig {
    /// 启用 Trace
    pub enabled: bool,
    
    /// Trace 采样率
    pub sample_rate: f32,
    
    /// 最大事件数
    pub max_events_per_trace: usize,
    
    /// 是否持久化
    pub persist: bool,
}

impl Default for TraceConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            sample_rate: 1.0,
            max_events_per_trace: 1000,
            persist: false,
        }
    }
}

impl SkillConfig {
    /// 从 TOML 字符串加载配置
    pub fn from_toml(toml_str: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(toml_str)
    }

    /// 转换为 TOML 字符串
    pub fn to_toml(&self) -> Result<String, toml::ser::Error> {
        toml::to_string_pretty(self)
    }

    /// 从文件加载配置
    pub fn from_file(path: &std::path::Path) -> Result<Self, Box<dyn std::error::Error>> {
        let content = std::fs::read_to_string(path)?;
        let config = Self::from_toml(&content)?;
        Ok(config)
    }

    /// 保存配置到文件
    pub fn save_to_file(&self, path: &std::path::Path) -> Result<(), Box<dyn std::error::Error>> {
        let content = self.to_toml()?;
        std::fs::write(path, content)?;
        Ok(())
    }
}

// ============================================================================
// 测试
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let config = SkillConfig::default();
        
        assert!(config.mcp.enabled);
        assert_eq!(config.intent_recognition.candidate_top_k, 10);
        assert!(config.security.require_confirmation_for_r2);
    }

    #[test]
    fn test_config_serialization() {
        let config = SkillConfig::default();
        let toml_str = config.to_toml().unwrap();
        
        assert!(toml_str.contains("[intent_recognition]"));
        assert!(toml_str.contains("[mcp]"));
        
        // 反序列化
        let loaded = SkillConfig::from_toml(&toml_str).unwrap();
        assert_eq!(loaded.intent_recognition.candidate_top_k, config.intent_recognition.candidate_top_k);
    }
}


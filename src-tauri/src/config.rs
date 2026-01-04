//! 应用配置管理

use serde::{Deserialize, Serialize};
use std::path::Path;
use crate::error::AppResult;

/// 模型级别配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelTierConfig {
    /// 初级模型 - 用于意图识别、简单任务
    #[serde(default = "default_basic_model")]
    pub basic: String,
    /// 中级模型 - 用于普通对话、搜索总结
    #[serde(default = "default_standard_model")]
    pub standard: String,
    /// 高级模型 - 用于复杂 Agent、深度推理
    #[serde(default = "default_advanced_model")]
    pub advanced: String,
}

impl Default for ModelTierConfig {
    fn default() -> Self {
        Self {
            basic: default_basic_model(),
            standard: default_standard_model(),
            advanced: default_advanced_model(),
        }
    }
}

fn default_basic_model() -> String {
    "qwen-turbo".to_string()
}

fn default_standard_model() -> String {
    "qwen-plus".to_string()
}

fn default_advanced_model() -> String {
    "qwen3-max".to_string()
}

/// 模型级别枚举
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelTier {
    /// 初级 - 意图识别、简单任务
    Basic,
    /// 中级 - 普通对话、搜索总结
    Standard,
    /// 高级 - 复杂 Agent、深度推理
    Advanced,
}

impl ModelTier {
    pub fn as_str(&self) -> &'static str {
        match self {
            ModelTier::Basic => "basic",
            ModelTier::Standard => "standard",
            ModelTier::Advanced => "advanced",
        }
    }
    
    pub fn description(&self) -> &'static str {
        match self {
            ModelTier::Basic => "初级 - 意图识别、简单任务",
            ModelTier::Standard => "中级 - 普通对话、搜索总结",
            ModelTier::Advanced => "高级 - 复杂 Agent、深度推理",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    // 外观
    pub theme: String,
    pub language: String,
    pub font_size: String,
    
    // 快捷键
    pub global_hotkey: String,
    pub launcher_hotkey: String,
    
    // 行为
    pub start_on_boot: bool,
    pub minimize_to_tray: bool,
    pub show_in_taskbar: bool,
    
    // 同步
    pub auto_sync: bool,
    pub sync_interval: u32,
    
    // 隐私
    pub default_security_level: u8,
    pub auto_lock_timeout: u32,
    
    // LLM
    pub prefer_local_llm: bool,
    pub llm_provider: String,
    
    // LLM 配置
    pub ollama_endpoint: String,
    pub local_model: String,
    pub cloud_model: String,
    
    // 百炼配置
    #[serde(default = "default_bailian_endpoint")]
    pub bailian_endpoint: String,
    #[serde(default = "default_bailian_model")]
    pub bailian_model: String,
    
    // 多模型路由配置
    #[serde(default)]
    pub model_tiers: ModelTierConfig,
}

fn default_bailian_endpoint() -> String {
    "https://dashscope.aliyuncs.com/compatible-mode/v1".to_string()
}

fn default_bailian_model() -> String {
    "qwen-max".to_string()
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            theme: "dark".to_string(),
            language: "zh-CN".to_string(),
            font_size: "medium".to_string(),
            global_hotkey: "Super+Space".to_string(),
            launcher_hotkey: "Ctrl+Shift+L".to_string(),
            start_on_boot: false,
            minimize_to_tray: true,
            show_in_taskbar: true,
            auto_sync: true,
            sync_interval: 5,
            default_security_level: 1,
            auto_lock_timeout: 30,
            prefer_local_llm: false,  // 默认优先使用百炼
            llm_provider: "bailian".to_string(),  // 默认使用百炼
            ollama_endpoint: "http://localhost:11434".to_string(),
            local_model: "qwen2.5:7b".to_string(),
            cloud_model: "gpt-4o-mini".to_string(),
            bailian_endpoint: default_bailian_endpoint(),
            bailian_model: default_bailian_model(),
            model_tiers: ModelTierConfig::default(),
        }
    }
}

impl AppConfig {
    /// 根据模型级别获取对应的模型名称
    pub fn get_model_for_tier(&self, tier: ModelTier) -> &str {
        match tier {
            ModelTier::Basic => &self.model_tiers.basic,
            ModelTier::Standard => &self.model_tiers.standard,
            ModelTier::Advanced => &self.model_tiers.advanced,
        }
    }
}

impl AppConfig {
    pub fn load(app_data_dir: &Path) -> AppResult<Self> {
        let config_path = app_data_dir.join("config.json");
        
        if config_path.exists() {
            let content = std::fs::read_to_string(&config_path)?;
            let config: AppConfig = serde_json::from_str(&content)?;
            Ok(config)
        } else {
            let config = AppConfig::default();
            config.save(app_data_dir)?;
            Ok(config)
        }
    }
    
    pub fn save(&self, app_data_dir: &Path) -> AppResult<()> {
        let config_path = app_data_dir.join("config.json");
        let content = serde_json::to_string_pretty(self)?;
        std::fs::write(config_path, content)?;
        Ok(())
    }
}


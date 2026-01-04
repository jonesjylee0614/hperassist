//! Skill 数据库模型

use serde::{Deserialize, Serialize};

/// 数据库中的 Skill 记录
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillRecord {
    pub id: String,
    pub version: String,
    pub schema_hash: Option<String>,
    pub name: String,
    pub description_short: String,
    pub description_long: Option<String>,
    pub args_schema: String,    // JSON 字符串
    pub result_schema: Option<String>,
    pub tags: Option<String>,   // JSON array
    pub aliases: Option<String>, // JSON array
    pub examples: Option<String>, // JSON array
    pub risk_level: i32,
    pub idempotent: bool,
    pub side_effect: bool,
    pub capabilities: Option<String>,
    pub source_type: String,
    pub source_server_id: Option<String>,
    pub source_endpoint: Option<String>,
    pub timeout_ms: i64,
    pub max_retries: i32,
    pub enabled: bool,
    pub deprecated: bool,
    pub replaced_by: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

/// 创建 Skill 请求
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateSkillRequest {
    pub id: String,
    pub version: Option<String>,
    pub name: String,
    pub description_short: String,
    pub description_long: Option<String>,
    pub args_schema: serde_json::Value,
    pub result_schema: Option<serde_json::Value>,
    pub tags: Option<Vec<String>>,
    pub aliases: Option<Vec<String>>,
    pub examples: Option<Vec<SkillExampleRecord>>,
    pub risk_level: Option<i32>,
    pub idempotent: Option<bool>,
    pub side_effect: Option<bool>,
    pub capabilities: Option<serde_json::Value>,
    pub source_type: String,
    pub source_server_id: Option<String>,
    pub source_endpoint: Option<String>,
    pub timeout_ms: Option<i64>,
    pub max_retries: Option<i32>,
}

/// 更新 Skill 请求
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct UpdateSkillRequest {
    pub name: Option<String>,
    pub description_short: Option<String>,
    pub description_long: Option<String>,
    pub args_schema: Option<serde_json::Value>,
    pub result_schema: Option<serde_json::Value>,
    pub tags: Option<Vec<String>>,
    pub aliases: Option<Vec<String>>,
    pub examples: Option<Vec<SkillExampleRecord>>,
    pub risk_level: Option<i32>,
    pub idempotent: Option<bool>,
    pub side_effect: Option<bool>,
    pub capabilities: Option<serde_json::Value>,
    pub timeout_ms: Option<i64>,
    pub max_retries: Option<i32>,
    pub enabled: Option<bool>,
    pub deprecated: Option<bool>,
    pub replaced_by: Option<String>,
}

/// Skill 示例记录
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillExampleRecord {
    pub input_text: String,
    pub arguments: serde_json::Value,
    pub result_summary: String,
}

/// Skill 查询条件
#[derive(Debug, Clone, Default)]
pub struct SkillQuery {
    pub source_type: Option<String>,
    pub enabled: Option<bool>,
    pub risk_level: Option<i32>,
    pub tags: Option<Vec<String>>,
    pub limit: Option<i32>,
    pub offset: Option<i32>,
}

impl SkillRecord {
    /// 转换为 Skill 类型
    pub fn to_skill(&self) -> crate::skill::types::Skill {
        use crate::skill::types::*;
        
        let tags: Vec<String> = self.tags
            .as_ref()
            .and_then(|s| serde_json::from_str(s).ok())
            .unwrap_or_default();
            
        let aliases: Vec<String> = self.aliases
            .as_ref()
            .and_then(|s| serde_json::from_str(s).ok())
            .unwrap_or_default();
            
        let examples: Vec<SkillExample> = self.examples
            .as_ref()
            .and_then(|s| serde_json::from_str::<Vec<SkillExampleRecord>>(s).ok())
            .map(|records| records.into_iter().map(|r| SkillExample {
                input_text: r.input_text,
                arguments: r.arguments,
                result_summary: r.result_summary,
            }).collect())
            .unwrap_or_default();
            
        let capabilities: SkillCapabilities = self.capabilities
            .as_ref()
            .and_then(|s| serde_json::from_str(s).ok())
            .unwrap_or_default();
            
        let source = match self.source_type.as_str() {
            "builtin" => SkillSource::Builtin,
            "mcp" => SkillSource::MCP {
                server_id: self.source_server_id.clone().unwrap_or_default(),
                endpoint: self.source_endpoint.clone().unwrap_or_default(),
            },
            "plugin" => SkillSource::Plugin {
                plugin_id: self.source_server_id.clone().unwrap_or_default(),
                plugin_path: self.source_endpoint.clone().unwrap_or_default(),
            },
            _ => SkillSource::Builtin,
        };
        
        let risk_level = match self.risk_level {
            0 => RiskLevel::R0,
            1 => RiskLevel::R1,
            2 => RiskLevel::R2,
            3 => RiskLevel::R3,
            _ => RiskLevel::R0,
        };
        
        Skill {
            id: self.id.clone(),
            version: self.version.clone(),
            schema_hash: self.schema_hash.clone().unwrap_or_default(),
            name: self.name.clone(),
            description_short: self.description_short.clone(),
            description_long: self.description_long.clone().unwrap_or_default(),
            args_schema: serde_json::from_str(&self.args_schema).unwrap_or_default(),
            result_schema: self.result_schema
                .as_ref()
                .and_then(|s| serde_json::from_str(s).ok())
                .unwrap_or_default(),
            tags,
            aliases,
            examples,
            risk_level,
            idempotent: self.idempotent,
            side_effect: self.side_effect,
            capabilities,
            source,
            enabled: self.enabled,
            deprecated: self.deprecated,
            replaced_by: self.replaced_by.clone(),
            timeout_ms: self.timeout_ms as u64,
            max_retries: self.max_retries as u32,
        }
    }
}


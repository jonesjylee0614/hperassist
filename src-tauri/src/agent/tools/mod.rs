//! Agent 工具注册

pub mod registry;

use serde::{Deserialize, Serialize};

/// 工具风险等级
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ToolRisk {
    R0, // 只读，无副作用
    R1, // 本地写入，可撤销
    R2, // 外部通信，不可撤销
    R3, // 高风险操作
}

/// 工具定义
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolDefinition {
    pub name: String,
    pub description: String,
    pub risk: ToolRisk,
    pub parameters: serde_json::Value,
}


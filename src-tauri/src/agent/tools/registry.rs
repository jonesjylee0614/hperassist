//! 工具注册表

use super::{ToolDefinition, ToolRisk};
use std::collections::HashMap;

/// 工具注册表
pub struct ToolRegistry {
    tools: HashMap<String, ToolDefinition>,
}

impl ToolRegistry {
    pub fn new() -> Self {
        let mut registry = Self {
            tools: HashMap::new(),
        };
        registry.register_builtin_tools();
        registry
    }

    fn register_builtin_tools(&mut self) {
        // 搜索工具 (R0)
        self.register(ToolDefinition {
            name: "search".to_string(),
            description: "搜索用户的记录".to_string(),
            risk: ToolRisk::R0,
            parameters: serde_json::json!({
                "query": "string"
            }),
        });

        // 文件读取工具 (R0)
        self.register(ToolDefinition {
            name: "read_file".to_string(),
            description: "读取文件内容".to_string(),
            risk: ToolRisk::R0,
            parameters: serde_json::json!({
                "path": "string"
            }),
        });

        // 创建记录工具 (R1)
        self.register(ToolDefinition {
            name: "create_entry".to_string(),
            description: "创建新的记录".to_string(),
            risk: ToolRisk::R1,
            parameters: serde_json::json!({
                "content": "string",
                "security_level": "number"
            }),
        });
    }

    pub fn register(&mut self, tool: ToolDefinition) {
        self.tools.insert(tool.name.clone(), tool);
    }

    pub fn get(&self, name: &str) -> Option<&ToolDefinition> {
        self.tools.get(name)
    }

    pub fn list(&self) -> Vec<&ToolDefinition> {
        self.tools.values().collect()
    }
}

impl Default for ToolRegistry {
    fn default() -> Self {
        Self::new()
    }
}


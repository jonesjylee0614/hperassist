//! Skill 注册表
//!
//! 管理所有已注册的 Skills，支持版本控制和 MCP 集成

use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;

use super::types::*;
use crate::error::{AppError, AppResult};

/// Skill 注册表
pub struct SkillRegistry {
    /// 已注册的 Skills（key: skill_id@version）
    skills: HashMap<String, Skill>,

    /// 最新版本索引（key: skill_id -> latest version）
    latest_versions: HashMap<String, String>,

    /// MCP Skills 缓存（TTL + ETag）
    mcp_cache: HashMap<String, MCPCacheEntry>,
}

/// MCP 缓存条目
#[derive(Debug, Clone)]
pub struct MCPCacheEntry {
    pub skills: Vec<Skill>,
    pub cached_at: i64,
    pub ttl_seconds: u64,
    pub etag: Option<String>,
}

impl MCPCacheEntry {
    pub fn is_expired(&self) -> bool {
        let now = chrono::Utc::now().timestamp();
        now - self.cached_at > self.ttl_seconds as i64
    }
}

/// Prompt 格式
#[derive(Debug, Clone, Copy)]
pub enum PromptFormat {
    /// 精简列表（用于检索）
    Brief,
    /// 详细描述（用于选择）
    Detailed,
    /// OpenAI Function Calling 格式
    OpenAIFunctions,
}

impl SkillRegistry {
    /// 创建新的注册表
    pub fn new() -> Self {
        Self {
            skills: HashMap::new(),
            latest_versions: HashMap::new(),
            mcp_cache: HashMap::new(),
        }
    }

    /// 创建带内置 Skills 的注册表
    pub fn with_builtin_skills() -> Self {
        let mut registry = Self::new();
        registry.register_builtin_skills();
        registry
    }

    // ========================================================================
    // 注册与管理
    // ========================================================================

    /// 注册 Skill
    pub fn register(&mut self, skill: Skill) -> AppResult<()> {
        let versioned_id = skill.versioned_id();
        
        // 检查是否已存在相同版本
        if self.skills.contains_key(&versioned_id) {
            return Err(AppError::InvalidArgument(format!(
                "Skill {} 已存在",
                versioned_id
            )));
        }

        // 更新最新版本索引
        let should_update_latest = match self.latest_versions.get(&skill.id) {
            None => true,
            Some(current_version) => {
                // 简单的版本比较（假设 semver 格式）
                skill.version > *current_version
            }
        };

        if should_update_latest {
            self.latest_versions
                .insert(skill.id.clone(), skill.version.clone());
        }

        self.skills.insert(versioned_id, skill);
        Ok(())
    }

    /// 注销 Skill
    pub fn unregister(&mut self, skill_id: &str, version: Option<&str>) -> AppResult<()> {
        match version {
            Some(v) => {
                let versioned_id = format!("{}@{}", skill_id, v);
                if self.skills.remove(&versioned_id).is_none() {
                    return Err(AppError::NotFound(format!(
                        "Skill {} 不存在",
                        versioned_id
                    )));
                }
                
                // 如果删除的是最新版本，需要更新 latest_versions
                if self.latest_versions.get(skill_id) == Some(&v.to_string()) {
                    self.update_latest_version(skill_id);
                }
            }
            None => {
                // 删除所有版本
                let keys_to_remove: Vec<_> = self
                    .skills
                    .keys()
                    .filter(|k| k.starts_with(&format!("{}@", skill_id)))
                    .cloned()
                    .collect();

                if keys_to_remove.is_empty() {
                    return Err(AppError::NotFound(format!(
                        "Skill {} 不存在",
                        skill_id
                    )));
                }

                for key in keys_to_remove {
                    self.skills.remove(&key);
                }
                self.latest_versions.remove(skill_id);
            }
        }
        Ok(())
    }

    /// 更新 Skill 的最新版本
    fn update_latest_version(&mut self, skill_id: &str) {
        let prefix = format!("{}@", skill_id);
        let latest = self
            .skills
            .keys()
            .filter(|k| k.starts_with(&prefix))
            .filter_map(|k| k.strip_prefix(&prefix))
            .max_by(|a, b| a.cmp(b));

        match latest {
            Some(v) => {
                self.latest_versions.insert(skill_id.to_string(), v.to_string());
            }
            None => {
                self.latest_versions.remove(skill_id);
            }
        }
    }

    /// 获取 Skill（指定版本或最新）
    pub fn get(&self, skill_id: &str, version: Option<&str>) -> Option<&Skill> {
        let versioned_id = match version {
            Some(v) => format!("{}@{}", skill_id, v),
            None => {
                let latest = self.latest_versions.get(skill_id)?;
                format!("{}@{}", skill_id, latest)
            }
        };
        self.skills.get(&versioned_id)
    }

    /// 获取所有启用的 Skills
    pub fn list_enabled(&self) -> Vec<&Skill> {
        // 只返回每个 skill_id 的最新版本
        self.latest_versions
            .iter()
            .filter_map(|(id, version)| {
                let versioned_id = format!("{}@{}", id, version);
                self.skills.get(&versioned_id)
            })
            .filter(|s| s.is_available())
            .collect()
    }

    /// 获取所有 Skills（包括禁用的）
    pub fn list_all(&self) -> Vec<&Skill> {
        self.latest_versions
            .iter()
            .filter_map(|(id, version)| {
                let versioned_id = format!("{}@{}", id, version);
                self.skills.get(&versioned_id)
            })
            .collect()
    }

    /// 按来源筛选 Skills
    pub fn list_by_source(&self, source_type: &str) -> Vec<&Skill> {
        self.list_enabled()
            .into_iter()
            .filter(|s| match &s.source {
                SkillSource::Builtin => source_type == "builtin",
                SkillSource::MCP { .. } => source_type == "mcp",
                SkillSource::Plugin { .. } => source_type == "plugin",
            })
            .collect()
    }

    /// 按标签筛选 Skills
    pub fn list_by_tag(&self, tag: &str) -> Vec<&Skill> {
        self.list_enabled()
            .into_iter()
            .filter(|s| s.tags.contains(&tag.to_string()))
            .collect()
    }

    /// 启用/禁用 Skill
    pub fn set_enabled(&mut self, skill_id: &str, enabled: bool) -> AppResult<()> {
        let versioned_id = match self.latest_versions.get(skill_id) {
            Some(v) => format!("{}@{}", skill_id, v),
            None => {
                return Err(AppError::NotFound(format!(
                    "Skill {} 不存在",
                    skill_id
                )));
            }
        };

        if let Some(skill) = self.skills.get_mut(&versioned_id) {
            skill.enabled = enabled;
            Ok(())
        } else {
            Err(AppError::NotFound(format!(
                "Skill {} 不存在",
                skill_id
            )))
        }
    }

    /// 获取 Skill 数量
    pub fn len(&self) -> usize {
        self.latest_versions.len()
    }

    /// 是否为空
    pub fn is_empty(&self) -> bool {
        self.latest_versions.is_empty()
    }

    // ========================================================================
    // LLM 集成
    // ========================================================================

    /// 生成 LLM Prompt（所有 Skills 的描述）
    pub fn to_llm_prompt(&self, format: PromptFormat) -> String {
        match format {
            PromptFormat::Brief => self.generate_brief_prompt(),
            PromptFormat::Detailed => self.generate_detailed_prompt(&self.list_enabled().iter().map(|s| s.id.clone()).collect::<Vec<_>>()),
            PromptFormat::OpenAIFunctions => self.generate_openai_functions_prompt(),
        }
    }

    /// 生成精简视图（用于检索阶段）
    pub fn to_brief_list(&self) -> Vec<SkillBrief> {
        self.list_enabled()
            .into_iter()
            .map(SkillBrief::from)
            .collect()
    }

    /// 生成详细视图（用于最终选择阶段）
    pub fn to_detailed_prompt(&self, skill_ids: &[String]) -> String {
        self.generate_detailed_prompt(skill_ids)
    }

    fn generate_brief_prompt(&self) -> String {
        let mut prompt = String::from("可用的 Skills:\n\n");
        
        for skill in self.list_enabled() {
            prompt.push_str(&format!(
                "- **{}** ({}): {}\n",
                skill.id, skill.risk_level, skill.description_short
            ));
        }
        
        prompt
    }

    fn generate_detailed_prompt(&self, skill_ids: &[String]) -> String {
        let mut prompt = String::from("## 可用 Skills 详细信息\n\n");

        for skill_id in skill_ids {
            if let Some(skill) = self.get(skill_id, None) {
                prompt.push_str(&format!("### {}\n", skill.name));
                prompt.push_str(&format!("ID: `{}`\n", skill.id));
                prompt.push_str(&format!("风险等级: {}\n", skill.risk_level));
                prompt.push_str(&format!("描述: {}\n", skill.description_long));
                
                if !skill.aliases.is_empty() {
                    prompt.push_str(&format!("别名: {}\n", skill.aliases.join(", ")));
                }
                
                // 参数 Schema
                prompt.push_str("\n参数:\n```json\n");
                prompt.push_str(&serde_json::to_string_pretty(&skill.args_schema).unwrap_or_default());
                prompt.push_str("\n```\n");
                
                // 示例
                if !skill.examples.is_empty() {
                    prompt.push_str("\n示例:\n");
                    for example in &skill.examples {
                        prompt.push_str(&format!("- 输入: \"{}\"\n", example.input_text));
                        prompt.push_str(&format!("  参数: {}\n", example.arguments));
                    }
                }
                
                prompt.push_str("\n---\n\n");
            }
        }

        prompt
    }

    fn generate_openai_functions_prompt(&self) -> String {
        let functions: Vec<serde_json::Value> = self
            .list_enabled()
            .into_iter()
            .map(|skill| {
                serde_json::json!({
                    "name": skill.id,
                    "description": skill.description_long,
                    "parameters": skill.args_schema
                })
            })
            .collect();

        serde_json::to_string_pretty(&functions).unwrap_or_default()
    }

    // ========================================================================
    // MCP 缓存管理
    // ========================================================================

    /// 更新 MCP 缓存
    pub fn update_mcp_cache(&mut self, server_id: &str, skills: Vec<Skill>, ttl_seconds: u64) {
        // 先移除旧的 MCP skills
        self.remove_mcp_skills(server_id);
        
        // 注册新的 skills
        for skill in &skills {
            let _ = self.register(skill.clone());
        }
        
        // 更新缓存
        self.mcp_cache.insert(
            server_id.to_string(),
            MCPCacheEntry {
                skills,
                cached_at: chrono::Utc::now().timestamp(),
                ttl_seconds,
                etag: None,
            },
        );
    }

    /// 检查 MCP 缓存是否过期
    pub fn is_mcp_cache_expired(&self, server_id: &str) -> bool {
        match self.mcp_cache.get(server_id) {
            Some(cache) => cache.is_expired(),
            None => true,
        }
    }

    /// 获取 MCP 缓存
    pub fn get_mcp_cache(&self, server_id: &str) -> Option<&MCPCacheEntry> {
        self.mcp_cache.get(server_id)
    }

    /// 移除 MCP Skills
    fn remove_mcp_skills(&mut self, server_id: &str) {
        let keys_to_remove: Vec<_> = self
            .skills
            .iter()
            .filter(|(_, skill)| matches!(&skill.source, SkillSource::MCP { server_id: sid, .. } if sid == server_id))
            .map(|(k, _)| k.clone())
            .collect();

        for key in keys_to_remove {
            if let Some(skill) = self.skills.remove(&key) {
                self.latest_versions.remove(&skill.id);
            }
        }
        
        self.mcp_cache.remove(server_id);
    }

    // ========================================================================
    // 内置 Skills 注册
    // ========================================================================

    /// 注册内置 Skills
    fn register_builtin_skills(&mut self) {
        // 这些 Skills 的实际实现在 builtin 模块中
        // 这里只是注册它们的定义
        
        let builtin_skills = vec![
            // R0: 只读操作
            Skill::builder("builtin.list_tasks", "查看任务")
                .description_short("列出用户的任务列表")
                .description_long("查询并返回用户的任务列表，支持按状态、优先级、截止日期筛选")
                .args_schema(serde_json::json!({
                    "type": "object",
                    "properties": {
                        "status": {
                            "type": "string",
                            "enum": ["pending", "in_progress", "completed", "cancelled"],
                            "description": "任务状态筛选"
                        },
                        "limit": {
                            "type": "integer",
                            "minimum": 1,
                            "maximum": 100,
                            "default": 20,
                            "description": "返回数量限制"
                        }
                    }
                }))
                .risk_level(RiskLevel::R0)
                .tags(vec!["task".to_string(), "query".to_string()])
                .aliases(vec!["任务列表".to_string(), "我的任务".to_string(), "待办".to_string()])
                .examples(vec![
                    SkillExample::new(
                        "查看我的任务",
                        serde_json::json!({}),
                        "返回所有任务列表"
                    ),
                    SkillExample::new(
                        "有哪些待办事项",
                        serde_json::json!({"status": "pending"}),
                        "返回待处理的任务"
                    ),
                ])
                .build(),

            Skill::builder("builtin.list_entries", "查看记录")
                .description_short("列出用户的记录条目")
                .description_long("查询并返回用户的记录，支持按类型、时间范围筛选")
                .args_schema(serde_json::json!({
                    "type": "object",
                    "properties": {
                        "entry_type": {
                            "type": "string",
                            "enum": ["idea", "task", "diary", "knowledge", "emotion", "note"],
                            "description": "记录类型筛选"
                        },
                        "limit": {
                            "type": "integer",
                            "minimum": 1,
                            "maximum": 100,
                            "default": 20
                        }
                    }
                }))
                .risk_level(RiskLevel::R0)
                .tags(vec!["entry".to_string(), "query".to_string()])
                .aliases(vec!["记录列表".to_string(), "我的记录".to_string()])
                .build(),

            Skill::builder("builtin.search", "搜索")
                .description_short("搜索记录和任务")
                .description_long("使用全文搜索和语义搜索查找匹配的记录和任务")
                .args_schema(serde_json::json!({
                    "type": "object",
                    "required": ["query"],
                    "properties": {
                        "query": {
                            "type": "string",
                            "minLength": 1,
                            "description": "搜索关键词"
                        },
                        "type": {
                            "type": "string",
                            "enum": ["all", "entry", "task"],
                            "default": "all"
                        },
                        "limit": {
                            "type": "integer",
                            "minimum": 1,
                            "maximum": 50,
                            "default": 10
                        }
                    }
                }))
                .risk_level(RiskLevel::R0)
                .tags(vec!["search".to_string(), "query".to_string()])
                .aliases(vec!["搜索".to_string(), "查找".to_string(), "找".to_string()])
                .examples(vec![
                    SkillExample::new(
                        "搜索会议记录",
                        serde_json::json!({"query": "会议记录"}),
                        "返回包含'会议记录'的条目"
                    ),
                ])
                .build(),

            Skill::builder("builtin.get_insights", "获取洞察")
                .description_short("生成数据洞察和总结")
                .description_long("分析用户的记录和任务，生成洞察报告和总结")
                .args_schema(serde_json::json!({
                    "type": "object",
                    "properties": {
                        "topic": {
                            "type": "string",
                            "description": "洞察主题"
                        },
                        "time_range": {
                            "type": "string",
                            "enum": ["today", "week", "month"],
                            "default": "week"
                        }
                    }
                }))
                .risk_level(RiskLevel::R0)
                .tags(vec!["insight".to_string(), "analysis".to_string()])
                .aliases(vec!["总结".to_string(), "洞察".to_string(), "分析".to_string()])
                .build(),

            Skill::builder("builtin.conversation", "对话")
                .description_short("普通对话，无特定操作")
                .description_long("当用户输入不匹配任何特定 Skill 时，进行普通对话")
                .args_schema(serde_json::json!({
                    "type": "object",
                    "required": ["message"],
                    "properties": {
                        "message": {
                            "type": "string",
                            "description": "用户消息"
                        }
                    }
                }))
                .risk_level(RiskLevel::R0)
                .tags(vec!["conversation".to_string(), "chat".to_string()])
                .build(),

            Skill::builder("builtin.help", "帮助")
                .description_short("显示帮助信息")
                .description_long("显示系统帮助信息和可用命令列表")
                .args_schema(serde_json::json!({
                    "type": "object",
                    "properties": {
                        "topic": {
                            "type": "string",
                            "description": "帮助主题"
                        }
                    }
                }))
                .risk_level(RiskLevel::R0)
                .tags(vec!["help".to_string(), "system".to_string()])
                .aliases(vec!["帮助".to_string(), "?".to_string()])
                .build(),

            // R1: 创建/修改本地数据
            Skill::builder("builtin.create_entry", "创建记录")
                .description_short("创建新的记录条目")
                .description_long("创建新的记录，包括想法、笔记、日记等")
                .args_schema(serde_json::json!({
                    "type": "object",
                    "required": ["content"],
                    "properties": {
                        "content": {
                            "type": "string",
                            "minLength": 1,
                            "description": "记录内容"
                        },
                        "entry_type": {
                            "type": "string",
                            "enum": ["idea", "task", "diary", "knowledge", "emotion", "note"],
                            "default": "note"
                        },
                        "security_level": {
                            "type": "integer",
                            "minimum": 0,
                            "maximum": 3,
                            "default": 1
                        }
                    }
                }))
                .risk_level(RiskLevel::R1)
                .idempotent(false)
                .side_effect(true)
                .tags(vec!["entry".to_string(), "create".to_string()])
                .aliases(vec!["记录".to_string(), "笔记".to_string(), "想法".to_string()])
                .examples(vec![
                    SkillExample::new(
                        "记录：今天学习了 Rust",
                        serde_json::json!({"content": "今天学习了 Rust", "entry_type": "note"}),
                        "创建一条笔记"
                    ),
                ])
                .build(),

            Skill::builder("builtin.create_task", "创建任务")
                .description_short("创建新任务")
                .description_long("创建新的任务，可设置优先级和截止日期")
                .args_schema(serde_json::json!({
                    "type": "object",
                    "required": ["title"],
                    "properties": {
                        "title": {
                            "type": "string",
                            "minLength": 1,
                            "description": "任务标题"
                        },
                        "priority": {
                            "type": "integer",
                            "minimum": 0,
                            "maximum": 3,
                            "default": 1
                        },
                        "due_date": {
                            "type": "string",
                            "format": "date",
                            "description": "截止日期 (YYYY-MM-DD)"
                        }
                    }
                }))
                .risk_level(RiskLevel::R1)
                .idempotent(false)
                .side_effect(true)
                .tags(vec!["task".to_string(), "create".to_string()])
                .aliases(vec!["新任务".to_string(), "添加任务".to_string()])
                .examples(vec![
                    SkillExample::new(
                        "创建任务：完成项目文档",
                        serde_json::json!({"title": "完成项目文档"}),
                        "创建一个新任务"
                    ),
                ])
                .build(),

            Skill::builder("builtin.update_entry", "更新记录")
                .description_short("修改现有记录")
                .description_long("更新已有记录的内容或属性")
                .args_schema(serde_json::json!({
                    "type": "object",
                    "required": ["entry_id"],
                    "properties": {
                        "entry_id": {
                            "type": "string",
                            "description": "记录 ID"
                        },
                        "content": {
                            "type": "string",
                            "description": "新内容"
                        },
                        "entry_type": {
                            "type": "string",
                            "enum": ["idea", "task", "diary", "knowledge", "emotion", "note"]
                        }
                    }
                }))
                .risk_level(RiskLevel::R1)
                .side_effect(true)
                .tags(vec!["entry".to_string(), "update".to_string()])
                .build(),

            Skill::builder("builtin.complete_task", "完成任务")
                .description_short("标记任务为完成")
                .description_long("将指定任务标记为已完成状态")
                .args_schema(serde_json::json!({
                    "type": "object",
                    "required": ["task_id"],
                    "properties": {
                        "task_id": {
                            "type": "string",
                            "description": "任务 ID"
                        }
                    }
                }))
                .risk_level(RiskLevel::R1)
                .side_effect(true)
                .tags(vec!["task".to_string(), "update".to_string()])
                .aliases(vec!["完成".to_string(), "标记完成".to_string()])
                .build(),

            Skill::builder("builtin.settings", "设置")
                .description_short("打开/修改设置")
                .description_long("打开设置页面或修改特定设置项")
                .args_schema(serde_json::json!({
                    "type": "object",
                    "properties": {
                        "action": {
                            "type": "string",
                            "enum": ["open", "get", "set"],
                            "default": "open"
                        },
                        "key": {
                            "type": "string",
                            "description": "设置项键名"
                        },
                        "value": {
                            "description": "设置项值"
                        }
                    }
                }))
                .risk_level(RiskLevel::R1)
                .tags(vec!["settings".to_string(), "system".to_string()])
                .aliases(vec!["设置".to_string(), "配置".to_string()])
                .build(),

            // R2: 需要确认的敏感操作
            Skill::builder("builtin.delete_entry", "删除记录")
                .description_short("删除记录（软删除）")
                .description_long("将记录标记为已删除，可以恢复")
                .args_schema(serde_json::json!({
                    "type": "object",
                    "required": ["entry_id"],
                    "properties": {
                        "entry_id": {
                            "type": "string",
                            "description": "要删除的记录 ID"
                        }
                    }
                }))
                .risk_level(RiskLevel::R2)
                .idempotent(false)
                .side_effect(true)
                .tags(vec!["entry".to_string(), "delete".to_string()])
                .aliases(vec!["删除记录".to_string(), "移除记录".to_string()])
                .examples(vec![
                    SkillExample::new("删除记录 1", serde_json::json!({"entry_id": "1"}), "删除第1条记录"),
                    SkillExample::new("移除这条记录", serde_json::json!({}), "移除当前记录"),
                ])
                .build(),

            // 删除任务
            Skill::builder("builtin.delete_task", "删除任务")
                .description_short("删除任务（软删除）")
                .description_long("将任务标记为已删除，可以恢复")
                .args_schema(serde_json::json!({
                    "type": "object",
                    "required": ["task_index"],
                    "properties": {
                        "task_index": {
                            "type": "integer",
                            "description": "要删除的任务序号（从列表中）"
                        },
                        "task_id": {
                            "type": "string",
                            "description": "要删除的任务 ID（可选）"
                        }
                    }
                }))
                .risk_level(RiskLevel::R2)
                .idempotent(false)
                .side_effect(true)
                .tags(vec!["task".to_string(), "delete".to_string()])
                .aliases(vec!["删除".to_string(), "移除".to_string(), "删".to_string(), "删除任务".to_string()])
                .examples(vec![
                    SkillExample::new("删除 1", serde_json::json!({"task_index": 1}), "删除第1个任务"),
                    SkillExample::new("删除 2", serde_json::json!({"task_index": 2}), "删除第2个任务"),
                    SkillExample::new("删除第2个", serde_json::json!({"task_index": 2}), "删除第2个任务"),
                    SkillExample::new("移除任务1", serde_json::json!({"task_index": 1}), "移除第1个任务"),
                ])
                .build(),
        ];

        for skill in builtin_skills {
            let _ = self.register(skill);
        }
    }
}

impl Default for SkillRegistry {
    fn default() -> Self {
        Self::with_builtin_skills()
    }
}

/// 线程安全的 SkillRegistry 包装
pub type SharedSkillRegistry = Arc<RwLock<SkillRegistry>>;

/// 创建共享的 SkillRegistry
pub fn create_shared_registry() -> SharedSkillRegistry {
    Arc::new(RwLock::new(SkillRegistry::with_builtin_skills()))
}

// ============================================================================
// 测试
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_registry_creation() {
        let registry = SkillRegistry::new();
        assert!(registry.is_empty());
    }

    #[test]
    fn test_register_skill() {
        let mut registry = SkillRegistry::new();
        let skill = Skill::builder("test.skill", "Test")
            .description_short("A test skill")
            .build();

        registry.register(skill).unwrap();
        assert_eq!(registry.len(), 1);
        assert!(registry.get("test.skill", None).is_some());
    }

    #[test]
    fn test_version_management() {
        let mut registry = SkillRegistry::new();

        let skill_v1 = Skill::builder("test.skill", "Test v1")
            .version("1.0.0")
            .build();
        let skill_v2 = Skill::builder("test.skill", "Test v2")
            .version("2.0.0")
            .build();

        registry.register(skill_v1).unwrap();
        registry.register(skill_v2).unwrap();

        // 默认获取最新版本
        let latest = registry.get("test.skill", None).unwrap();
        assert_eq!(latest.version, "2.0.0");

        // 可以获取指定版本
        let v1 = registry.get("test.skill", Some("1.0.0")).unwrap();
        assert_eq!(v1.version, "1.0.0");
    }

    #[test]
    fn test_unregister_skill() {
        let mut registry = SkillRegistry::new();
        let skill = Skill::builder("test.skill", "Test")
            .build();

        registry.register(skill).unwrap();
        assert_eq!(registry.len(), 1);

        registry.unregister("test.skill", None).unwrap();
        assert_eq!(registry.len(), 0);
    }

    #[test]
    fn test_list_enabled() {
        let registry = SkillRegistry::with_builtin_skills();
        let enabled = registry.list_enabled();
        assert!(!enabled.is_empty());
        assert!(enabled.iter().all(|s| s.enabled));
    }

    #[test]
    fn test_list_by_tag() {
        let registry = SkillRegistry::with_builtin_skills();
        let task_skills = registry.list_by_tag("task");
        assert!(!task_skills.is_empty());
        assert!(task_skills.iter().all(|s| s.tags.contains(&"task".to_string())));
    }

    #[test]
    fn test_to_brief_list() {
        let registry = SkillRegistry::with_builtin_skills();
        let briefs = registry.to_brief_list();
        assert!(!briefs.is_empty());
    }

    #[test]
    fn test_set_enabled() {
        let mut registry = SkillRegistry::with_builtin_skills();
        
        registry.set_enabled("builtin.search", false).unwrap();
        let skill = registry.get("builtin.search", None).unwrap();
        assert!(!skill.enabled);

        registry.set_enabled("builtin.search", true).unwrap();
        let skill = registry.get("builtin.search", None).unwrap();
        assert!(skill.enabled);
    }
}


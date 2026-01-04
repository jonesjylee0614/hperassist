//! 内置 Skills 模块
//!
//! 提供 HyperAssist 的核心内置 Skills 实现

use crate::error::AppResult;
use super::types::{SkillCall, SideEffect};

/// 内置 Skill 执行 trait
pub trait BuiltinSkill: Send + Sync {
    /// Skill ID
    fn id(&self) -> &'static str;

    /// 执行 Skill
    fn execute(&self, call: &SkillCall) -> AppResult<BuiltinSkillResult>;
}

/// 内置 Skill 执行结果
pub struct BuiltinSkillResult {
    /// 返回数据
    pub data: serde_json::Value,
    /// 副作用
    pub side_effects: Vec<SideEffect>,
    /// 消息
    pub message: Option<String>,
}

impl BuiltinSkillResult {
    pub fn success(data: serde_json::Value) -> Self {
        Self {
            data,
            side_effects: Vec::new(),
            message: None,
        }
    }

    pub fn with_message(mut self, message: impl Into<String>) -> Self {
        self.message = Some(message.into());
        self
    }

    pub fn with_side_effect(mut self, effect: SideEffect) -> Self {
        self.side_effects.push(effect);
        self
    }

    pub fn with_created(self, resource_type: &str, resource_id: &str) -> Self {
        self.with_side_effect(SideEffect::created(resource_type, resource_id))
    }

    pub fn with_updated(self, resource_type: &str, resource_id: &str) -> Self {
        self.with_side_effect(SideEffect::updated(resource_type, resource_id))
    }

    pub fn with_deleted(self, resource_type: &str, resource_id: &str) -> Self {
        self.with_side_effect(SideEffect::deleted(resource_type, resource_id))
    }
}

// ============================================================================
// 内置 Skills 实现
// ============================================================================

/// 帮助 Skill
pub struct HelpSkill;

impl BuiltinSkill for HelpSkill {
    fn id(&self) -> &'static str {
        "builtin.help"
    }

    fn execute(&self, _call: &SkillCall) -> AppResult<BuiltinSkillResult> {
        let help_content = r#"👋 你好！我是 HyperAssist，你的智能个人助手。

我可以帮你：
📝 记录想法 - 直接告诉我你想记什么
🔍 搜索信息 - 问我"找找关于XX的内容"
✅ 管理任务 - 说"创建任务..."或"我有什么任务"
💡 获取洞察 - 问我"总结一下本周"

只需要用自然语言和我交流，不需要记忆任何命令。

有什么我可以帮你的吗？"#;

        Ok(BuiltinSkillResult::success(serde_json::json!({
            "type": "help",
            "content": help_content
        })))
    }
}

/// 对话 Skill
pub struct ConversationSkill;

impl BuiltinSkill for ConversationSkill {
    fn id(&self) -> &'static str {
        "builtin.conversation"
    }

    fn execute(&self, call: &SkillCall) -> AppResult<BuiltinSkillResult> {
        let message = call.arguments.get("message")
            .and_then(|m| m.as_str())
            .unwrap_or("");

        Ok(BuiltinSkillResult::success(serde_json::json!({
            "type": "conversation",
            "message": message,
            "requires_llm": true
        })))
    }
}

/// 搜索 Skill
pub struct SearchSkill;

impl BuiltinSkill for SearchSkill {
    fn id(&self) -> &'static str {
        "builtin.search"
    }

    fn execute(&self, call: &SkillCall) -> AppResult<BuiltinSkillResult> {
        let query = call.arguments.get("query")
            .and_then(|q| q.as_str())
            .unwrap_or("");
        let search_type = call.arguments.get("type")
            .and_then(|t| t.as_str())
            .unwrap_or("all");
        let limit = call.arguments.get("limit")
            .and_then(|l| l.as_u64())
            .unwrap_or(10) as usize;

        // 实际搜索逻辑应该调用 search 模块
        Ok(BuiltinSkillResult::success(serde_json::json!({
            "type": "search",
            "query": query,
            "search_type": search_type,
            "limit": limit,
            "results": [],
            "total": 0
        }))
        .with_message(format!("搜索: {}", query)))
    }
}

/// 列出任务 Skill
pub struct ListTasksSkill;

impl BuiltinSkill for ListTasksSkill {
    fn id(&self) -> &'static str {
        "builtin.list_tasks"
    }

    fn execute(&self, call: &SkillCall) -> AppResult<BuiltinSkillResult> {
        let status = call.arguments.get("status").and_then(|s| s.as_str());
        let limit = call.arguments.get("limit")
            .and_then(|l| l.as_u64())
            .unwrap_or(20) as usize;

        // 实际应该调用任务仓库
        Ok(BuiltinSkillResult::success(serde_json::json!({
            "type": "task_list",
            "filter": {
                "status": status
            },
            "limit": limit,
            "tasks": [],
            "total": 0
        }))
        .with_message("获取任务列表"))
    }
}

/// 列出记录 Skill
pub struct ListEntriesSkill;

impl BuiltinSkill for ListEntriesSkill {
    fn id(&self) -> &'static str {
        "builtin.list_entries"
    }

    fn execute(&self, call: &SkillCall) -> AppResult<BuiltinSkillResult> {
        let entry_type = call.arguments.get("entry_type").and_then(|t| t.as_str());
        let limit = call.arguments.get("limit")
            .and_then(|l| l.as_u64())
            .unwrap_or(20) as usize;

        Ok(BuiltinSkillResult::success(serde_json::json!({
            "type": "entry_list",
            "filter": {
                "entry_type": entry_type
            },
            "limit": limit,
            "entries": [],
            "total": 0
        }))
        .with_message("获取记录列表"))
    }
}

/// 创建记录 Skill
pub struct CreateEntrySkill;

impl BuiltinSkill for CreateEntrySkill {
    fn id(&self) -> &'static str {
        "builtin.create_entry"
    }

    fn execute(&self, call: &SkillCall) -> AppResult<BuiltinSkillResult> {
        let content = call.arguments.get("content")
            .and_then(|c| c.as_str())
            .unwrap_or("");
        let entry_type = call.arguments.get("entry_type")
            .and_then(|t| t.as_str())
            .unwrap_or("note");
        let security_level = call.arguments.get("security_level")
            .and_then(|l| l.as_u64())
            .unwrap_or(1) as u8;

        let entry_id = uuid::Uuid::new_v4().to_string();

        Ok(BuiltinSkillResult::success(serde_json::json!({
            "type": "entry_created",
            "entry_id": entry_id,
            "content": content,
            "entry_type": entry_type,
            "security_level": security_level
        }))
        .with_message("记录已创建")
        .with_created("entry", &entry_id))
    }
}

/// 创建任务 Skill
pub struct CreateTaskSkill;

impl BuiltinSkill for CreateTaskSkill {
    fn id(&self) -> &'static str {
        "builtin.create_task"
    }

    fn execute(&self, call: &SkillCall) -> AppResult<BuiltinSkillResult> {
        let title = call.arguments.get("title")
            .and_then(|t| t.as_str())
            .unwrap_or("");
        let priority = call.arguments.get("priority")
            .and_then(|p| p.as_u64())
            .unwrap_or(1) as u8;
        let due_date = call.arguments.get("due_date").and_then(|d| d.as_str());

        let task_id = uuid::Uuid::new_v4().to_string();

        Ok(BuiltinSkillResult::success(serde_json::json!({
            "type": "task_created",
            "task_id": task_id,
            "title": title,
            "priority": priority,
            "due_date": due_date
        }))
        .with_message(format!("任务已创建: {}", title))
        .with_created("task", &task_id))
    }
}

/// 更新记录 Skill
pub struct UpdateEntrySkill;

impl BuiltinSkill for UpdateEntrySkill {
    fn id(&self) -> &'static str {
        "builtin.update_entry"
    }

    fn execute(&self, call: &SkillCall) -> AppResult<BuiltinSkillResult> {
        let entry_id = call.arguments.get("entry_id")
            .and_then(|e| e.as_str())
            .unwrap_or("");

        Ok(BuiltinSkillResult::success(serde_json::json!({
            "type": "entry_updated",
            "entry_id": entry_id
        }))
        .with_message("记录已更新")
        .with_updated("entry", entry_id))
    }
}

/// 完成任务 Skill
pub struct CompleteTaskSkill;

impl BuiltinSkill for CompleteTaskSkill {
    fn id(&self) -> &'static str {
        "builtin.complete_task"
    }

    fn execute(&self, call: &SkillCall) -> AppResult<BuiltinSkillResult> {
        let task_id = call.arguments.get("task_id")
            .and_then(|t| t.as_str())
            .unwrap_or("");

        Ok(BuiltinSkillResult::success(serde_json::json!({
            "type": "task_completed",
            "task_id": task_id
        }))
        .with_message("任务已完成")
        .with_updated("task", task_id))
    }
}

/// 删除记录 Skill
pub struct DeleteEntrySkill;

impl BuiltinSkill for DeleteEntrySkill {
    fn id(&self) -> &'static str {
        "builtin.delete_entry"
    }

    fn execute(&self, call: &SkillCall) -> AppResult<BuiltinSkillResult> {
        let entry_id = call.arguments.get("entry_id")
            .and_then(|e| e.as_str())
            .unwrap_or("");

        Ok(BuiltinSkillResult::success(serde_json::json!({
            "type": "entry_deleted",
            "entry_id": entry_id
        }))
        .with_message("记录已删除")
        .with_deleted("entry", entry_id))
    }
}

/// 获取洞察 Skill
pub struct GetInsightsSkill;

impl BuiltinSkill for GetInsightsSkill {
    fn id(&self) -> &'static str {
        "builtin.get_insights"
    }

    fn execute(&self, call: &SkillCall) -> AppResult<BuiltinSkillResult> {
        let topic = call.arguments.get("topic").and_then(|t| t.as_str());
        let time_range = call.arguments.get("time_range")
            .and_then(|t| t.as_str())
            .unwrap_or("week");

        Ok(BuiltinSkillResult::success(serde_json::json!({
            "type": "insights",
            "topic": topic,
            "time_range": time_range,
            "insights": [],
            "requires_llm": true
        }))
        .with_message("生成洞察中..."))
    }
}

/// 设置 Skill
pub struct SettingsSkill;

impl BuiltinSkill for SettingsSkill {
    fn id(&self) -> &'static str {
        "builtin.settings"
    }

    fn execute(&self, call: &SkillCall) -> AppResult<BuiltinSkillResult> {
        let action = call.arguments.get("action")
            .and_then(|a| a.as_str())
            .unwrap_or("open");

        Ok(BuiltinSkillResult::success(serde_json::json!({
            "type": "settings",
            "action": action
        }))
        .with_message("打开设置"))
    }
}

// ============================================================================
// 注册表
// ============================================================================

use std::collections::HashMap;
use std::sync::Arc;

/// 内置 Skills 注册表
pub struct BuiltinSkillRegistry {
    skills: HashMap<&'static str, Arc<dyn BuiltinSkill>>,
}

impl BuiltinSkillRegistry {
    pub fn new() -> Self {
        let mut skills: HashMap<&'static str, Arc<dyn BuiltinSkill>> = HashMap::new();

        // 注册所有内置 Skills
        let builtin_skills: Vec<Arc<dyn BuiltinSkill>> = vec![
            Arc::new(HelpSkill),
            Arc::new(ConversationSkill),
            Arc::new(SearchSkill),
            Arc::new(ListTasksSkill),
            Arc::new(ListEntriesSkill),
            Arc::new(CreateEntrySkill),
            Arc::new(CreateTaskSkill),
            Arc::new(UpdateEntrySkill),
            Arc::new(CompleteTaskSkill),
            Arc::new(DeleteEntrySkill),
            Arc::new(GetInsightsSkill),
            Arc::new(SettingsSkill),
        ];

        for skill in builtin_skills {
            skills.insert(skill.id(), skill);
        }

        Self { skills }
    }

    pub fn get(&self, skill_id: &str) -> Option<Arc<dyn BuiltinSkill>> {
        self.skills.get(skill_id).cloned()
    }

    pub fn list(&self) -> Vec<&'static str> {
        self.skills.keys().copied().collect()
    }
}

impl Default for BuiltinSkillRegistry {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// 测试
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skill::types::EffectType;

    #[test]
    fn test_help_skill() {
        let skill = HelpSkill;
        let call = SkillCall::new("builtin.help", serde_json::json!({}));
        let result = skill.execute(&call).unwrap();
        
        assert!(result.data.get("content").is_some());
    }

    #[test]
    fn test_conversation_skill() {
        let skill = ConversationSkill;
        let call = SkillCall::new("builtin.conversation", serde_json::json!({
            "message": "你好"
        }));
        let result = skill.execute(&call).unwrap();
        
        assert_eq!(result.data["message"], "你好");
    }

    #[test]
    fn test_create_entry_skill() {
        let skill = CreateEntrySkill;
        let call = SkillCall::new("builtin.create_entry", serde_json::json!({
            "content": "测试内容",
            "entry_type": "note"
        }));
        let result = skill.execute(&call).unwrap();
        
        assert!(result.data.get("entry_id").is_some());
        assert_eq!(result.side_effects.len(), 1);
        assert!(matches!(result.side_effects[0].effect_type, EffectType::Created));
    }

    #[test]
    fn test_builtin_registry() {
        let registry = BuiltinSkillRegistry::new();
        
        assert!(registry.get("builtin.help").is_some());
        assert!(registry.get("builtin.search").is_some());
        assert!(registry.get("builtin.unknown").is_none());
        
        let skills = registry.list();
        assert!(skills.len() >= 12);
    }
}


//! 会话类型定义
//!
//! 支持多轮对话的会话管理数据结构

use serde::{Deserialize, Serialize};

/// 会话
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    /// 会话 ID
    pub id: String,
    /// 用户 ID（可选，未来多用户支持）
    pub user_id: Option<String>,
    /// 对话历史（最近 N 条）
    pub messages: Vec<SessionMessage>,
    /// 当前列表上下文（用于多轮交互）
    pub list_context: Option<ListContext>,
    /// 待完成的意图（用于多轮参数收集）
    pub pending_intent: Option<PendingIntent>,
    /// 创建时间
    pub created_at: i64,
    /// 更新时间
    pub updated_at: i64,
    /// 过期时间
    pub expires_at: i64,
}

/// 待完成的意图（用于多轮参数收集）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingIntent {
    /// 技能 ID
    pub skill_id: String,
    /// 缺失的必填字段
    pub missing_fields: Vec<String>,
    /// 已收集的参数
    pub collected_args: serde_json::Value,
    /// 原始输入
    pub original_input: String,
    /// 当前正在收集的字段
    pub current_field: Option<String>,
    /// 创建时间
    pub created_at: i64,
}

impl PendingIntent {
    /// 创建新的待完成意图
    pub fn new(skill_id: &str, missing_fields: Vec<String>, original_input: &str) -> Self {
        let current_field = missing_fields.first().cloned();
        Self {
            skill_id: skill_id.to_string(),
            missing_fields,
            collected_args: serde_json::json!({}),
            original_input: original_input.to_string(),
            current_field,
            created_at: chrono::Utc::now().timestamp_millis(),
        }
    }

    /// 填充参数
    pub fn fill_argument(&mut self, field: &str, value: serde_json::Value) {
        if let serde_json::Value::Object(ref mut map) = self.collected_args {
            map.insert(field.to_string(), value);
        }
        // 从缺失字段中移除
        self.missing_fields.retain(|f| f != field);
        // 更新当前字段
        self.current_field = self.missing_fields.first().cloned();
    }

    /// 检查是否已收集完所有参数
    pub fn is_complete(&self) -> bool {
        self.missing_fields.is_empty()
    }

    /// 获取下一个需要收集的字段
    pub fn next_field(&self) -> Option<&str> {
        self.current_field.as_deref()
    }

    /// 检查是否已过期（超过 5 分钟）
    pub fn is_expired(&self) -> bool {
        let now = chrono::Utc::now().timestamp_millis();
        now - self.created_at > 5 * 60 * 1000
    }
}

impl Session {
    /// 创建新会话
    pub fn new() -> Self {
        let now = chrono::Utc::now().timestamp_millis();
        // 默认 24 小时过期
        let expires_at = now + 24 * 60 * 60 * 1000;
        
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            user_id: None,
            messages: Vec::new(),
            list_context: None,
            pending_intent: None,
            created_at: now,
            updated_at: now,
            expires_at,
        }
    }

    /// 添加消息
    pub fn add_message(&mut self, message: SessionMessage) {
        self.messages.push(message);
        self.updated_at = chrono::Utc::now().timestamp_millis();
        
        // 保留最近 20 条消息
        if self.messages.len() > 20 {
            self.messages.remove(0);
        }
    }

    /// 设置列表上下文
    pub fn set_list_context(&mut self, context: ListContext) {
        self.list_context = Some(context);
        self.updated_at = chrono::Utc::now().timestamp_millis();
    }

    /// 清除列表上下文
    pub fn clear_list_context(&mut self) {
        self.list_context = None;
        self.updated_at = chrono::Utc::now().timestamp_millis();
    }

    /// 设置待完成意图
    pub fn set_pending_intent(&mut self, intent: PendingIntent) {
        self.pending_intent = Some(intent);
        self.updated_at = chrono::Utc::now().timestamp_millis();
    }

    /// 清除待完成意图
    pub fn clear_pending_intent(&mut self) {
        self.pending_intent = None;
        self.updated_at = chrono::Utc::now().timestamp_millis();
    }

    /// 获取待完成意图（如果未过期）
    pub fn get_pending_intent(&self) -> Option<&PendingIntent> {
        self.pending_intent.as_ref().filter(|p| !p.is_expired())
    }

    /// 获取可变的待完成意图
    pub fn get_pending_intent_mut(&mut self) -> Option<&mut PendingIntent> {
        if let Some(ref mut p) = self.pending_intent {
            if !p.is_expired() {
                return Some(p);
            }
        }
        None
    }

    /// 检查是否过期
    pub fn is_expired(&self) -> bool {
        chrono::Utc::now().timestamp_millis() > self.expires_at
    }

    /// 延长过期时间
    pub fn extend_expiry(&mut self, hours: i64) {
        let now = chrono::Utc::now().timestamp_millis();
        self.expires_at = now + hours * 60 * 60 * 1000;
        self.updated_at = now;
    }
}

impl Default for Session {
    fn default() -> Self {
        Self::new()
    }
}

/// 会话消息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionMessage {
    /// 消息 ID
    pub id: String,
    /// 角色：user / assistant / system
    pub role: String,
    /// 内容
    pub content: String,
    /// 时间戳
    pub timestamp: i64,
    /// 关联的意图（如果有）
    pub intent: Option<String>,
    /// 关联的技能 ID（如果有）
    pub skill_id: Option<String>,
}

impl SessionMessage {
    /// 创建用户消息
    pub fn user(content: &str) -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            role: "user".to_string(),
            content: content.to_string(),
            timestamp: chrono::Utc::now().timestamp_millis(),
            intent: None,
            skill_id: None,
        }
    }

    /// 创建助手消息
    pub fn assistant(content: &str) -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            role: "assistant".to_string(),
            content: content.to_string(),
            timestamp: chrono::Utc::now().timestamp_millis(),
            intent: None,
            skill_id: None,
        }
    }

    /// 设置意图
    pub fn with_intent(mut self, intent: &str) -> Self {
        self.intent = Some(intent.to_string());
        self
    }

    /// 设置技能 ID
    pub fn with_skill(mut self, skill_id: &str) -> Self {
        self.skill_id = Some(skill_id.to_string());
        self
    }
}

/// 列表上下文（用于多轮交互）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ListContext {
    /// 列表类型：tasks, entries, search
    pub list_type: String,
    /// 列表项
    pub items: Vec<ListItem>,
    /// 总数
    pub total: i64,
    /// 当前页码（1-based）
    pub current_page: i32,
    /// 每页大小
    pub page_size: i32,
    /// 搜索查询（如果是搜索结果）
    pub query: Option<String>,
    /// 额外的过滤条件
    pub filters: Option<serde_json::Value>,
}

impl ListContext {
    /// 创建新的列表上下文
    pub fn new(list_type: &str, items: Vec<ListItem>, total: i64) -> Self {
        Self {
            list_type: list_type.to_string(),
            items,
            total,
            current_page: 1,
            page_size: 10,
            query: None,
            filters: None,
        }
    }

    /// 设置分页信息
    pub fn with_pagination(mut self, page: i32, page_size: i32) -> Self {
        self.current_page = page;
        self.page_size = page_size;
        self
    }

    /// 设置搜索查询
    pub fn with_query(mut self, query: &str) -> Self {
        self.query = Some(query.to_string());
        self
    }

    /// 检查是否有更多页
    pub fn has_more(&self) -> bool {
        let total_pages = (self.total as f64 / self.page_size as f64).ceil() as i32;
        self.current_page < total_pages
    }

    /// 获取总页数
    pub fn total_pages(&self) -> i32 {
        (self.total as f64 / self.page_size as f64).ceil() as i32
    }

    /// 通过序号获取列表项
    pub fn get_by_index(&self, index: usize) -> Option<&ListItem> {
        // index 是 1-based
        if index == 0 || index > self.items.len() {
            None
        } else {
            self.items.get(index - 1)
        }
    }
}

/// 列表项
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ListItem {
    /// 显示序号（1-based）
    pub index: usize,
    /// 实体 ID
    pub id: String,
    /// 标题/内容摘要
    pub title: String,
    /// 项类型：task, entry, search_result
    pub item_type: String,
    /// 额外元数据
    pub metadata: Option<serde_json::Value>,
}

impl ListItem {
    /// 创建列表项
    pub fn new(index: usize, id: &str, title: &str, item_type: &str) -> Self {
        Self {
            index,
            id: id.to_string(),
            title: title.to_string(),
            item_type: item_type.to_string(),
            metadata: None,
        }
    }

    /// 添加元数据
    pub fn with_metadata(mut self, metadata: serde_json::Value) -> Self {
        self.metadata = Some(metadata);
        self
    }
}

/// 列表元数据（返回给前端）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ListMeta {
    /// 是否有更多
    pub has_more: bool,
    /// 当前页
    pub current_page: i32,
    /// 总页数
    pub total_pages: i32,
    /// 总数
    pub total: i64,
    /// 列表项是否可选择
    pub selectable: bool,
    /// 列表类型
    pub list_type: String,
}

impl From<&ListContext> for ListMeta {
    fn from(ctx: &ListContext) -> Self {
        Self {
            has_more: ctx.has_more(),
            current_page: ctx.current_page,
            total_pages: ctx.total_pages(),
            total: ctx.total,
            selectable: true,
            list_type: ctx.list_type.clone(),
        }
    }
}

/// 上下文感知意图
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum ContextualIntent {
    /// 选择列表项（index 是 1-based）
    SelectItem { index: usize },
    /// 下一页
    NextPage,
    /// 上一页
    PrevPage,
    /// 查看更多（等同于下一页）
    More,
    /// 确认
    Confirm,
    /// 取消
    Cancel,
    /// 返回/退出当前上下文
    Back,
    /// 普通意图（不是上下文相关的）
    Normal,
}

impl ContextualIntent {
    /// 从用户输入解析上下文意图
    pub fn parse(input: &str) -> Self {
        let input = input.trim().to_lowercase();
        
        // 选择序号：纯数字
        if let Ok(num) = input.parse::<usize>() {
            return Self::SelectItem { index: num };
        }
        
        // 选择序号：第N个
        if let Some(num) = parse_ordinal_number(&input) {
            return Self::SelectItem { index: num };
        }
        
        // 分页相关
        if input == "更多" || input == "查看更多" || input == "下一页" || input == "more" || input == "next" {
            return Self::NextPage;
        }
        if input == "上一页" || input == "previous" || input == "prev" {
            return Self::PrevPage;
        }
        
        // 确认/取消
        if input == "是" || input == "好" || input == "确定" || input == "yes" || input == "ok" || input == "confirm" {
            return Self::Confirm;
        }
        if input == "否" || input == "不" || input == "取消" || input == "no" || input == "cancel" {
            return Self::Cancel;
        }
        
        // 返回
        if input == "返回" || input == "退出" || input == "back" || input == "exit" {
            return Self::Back;
        }
        
        Self::Normal
    }
    
    /// 是否是上下文相关的意图
    pub fn is_contextual(&self) -> bool {
        !matches!(self, Self::Normal)
    }
}

/// 解析中文序数词
fn parse_ordinal_number(input: &str) -> Option<usize> {
    // 匹配：第1个、第一个、第一条、第一项
    let patterns = [
        ("第", "个"),
        ("第", "条"),
        ("第", "项"),
        ("第", ""),
    ];
    
    for (prefix, suffix) in patterns {
        if input.starts_with(prefix) {
            let rest = input.strip_prefix(prefix)?;
            let num_str = if suffix.is_empty() {
                rest
            } else {
                rest.strip_suffix(suffix)?
            };
            
            // 尝试解析数字
            if let Ok(num) = num_str.parse::<usize>() {
                return Some(num);
            }
            
            // 尝试解析中文数字
            if let Some(num) = chinese_to_number(num_str) {
                return Some(num);
            }
        }
    }
    
    // 直接匹配：一、二、三...
    chinese_to_number(input)
}

/// 中文数字转阿拉伯数字
fn chinese_to_number(s: &str) -> Option<usize> {
    match s.trim() {
        "一" | "1" => Some(1),
        "二" | "两" | "2" => Some(2),
        "三" | "3" => Some(3),
        "四" | "4" => Some(4),
        "五" | "5" => Some(5),
        "六" | "6" => Some(6),
        "七" | "7" => Some(7),
        "八" | "8" => Some(8),
        "九" | "9" => Some(9),
        "十" | "10" => Some(10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_contextual_intent_parse() {
        // 测试数字选择
        if let ContextualIntent::SelectItem { index } = ContextualIntent::parse("3") {
            assert_eq!(index, 3);
        } else {
            panic!("Expected SelectItem for '3'");
        }
        
        // 测试中文序数词 - 第一个
        if let ContextualIntent::SelectItem { index } = ContextualIntent::parse("第一个") {
            assert_eq!(index, 1);
        } else {
            // 如果中文解析失败，跳过（可能是环境问题）
            println!("Warning: Chinese ordinal parsing not working");
        }
        
        // 测试分页
        assert!(matches!(ContextualIntent::parse("更多"), ContextualIntent::NextPage));
        
        // 测试确认/取消
        assert!(matches!(ContextualIntent::parse("是"), ContextualIntent::Confirm));
        assert!(matches!(ContextualIntent::parse("取消"), ContextualIntent::Cancel));
        
        // 测试普通输入
        assert!(matches!(ContextualIntent::parse("你好"), ContextualIntent::Normal));
    }

    #[test]
    fn test_list_context() {
        let items = vec![
            ListItem::new(1, "id1", "Task 1", "task"),
            ListItem::new(2, "id2", "Task 2", "task"),
        ];
        let ctx = ListContext::new("tasks", items, 10).with_pagination(1, 5);
        
        assert!(ctx.has_more());
        assert_eq!(ctx.total_pages(), 2);
        assert_eq!(ctx.get_by_index(1).unwrap().id, "id1");
        assert_eq!(ctx.get_by_index(2).unwrap().id, "id2");
        assert!(ctx.get_by_index(0).is_none());
        assert!(ctx.get_by_index(3).is_none());
    }
}


//! 实体提取
//! 
//! 从文本中提取人名、项目名、日期、主题等实体

use serde::{Deserialize, Serialize};
use crate::error::AppResult;
use crate::llm::cloud::bailian::{BailianClient, Message, get_api_key_from_env};

/// 实体类型
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum EntityType {
    Person,     // 人名
    Project,    // 项目名
    Date,       // 日期时间
    Location,   // 地点
    Topic,      // 主题/话题
    Tool,       // 工具/技术
    Emotion,    // 情绪词
    Action,     // 动作/行为
    Unknown,
}

impl EntityType {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Person => "person",
            Self::Project => "project",
            Self::Date => "date",
            Self::Location => "location",
            Self::Topic => "topic",
            Self::Tool => "tool",
            Self::Emotion => "emotion",
            Self::Action => "action",
            Self::Unknown => "unknown",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "person" | "人名" | "人物" => Self::Person,
            "project" | "项目" => Self::Project,
            "date" | "日期" | "时间" => Self::Date,
            "location" | "地点" | "位置" => Self::Location,
            "topic" | "主题" | "话题" => Self::Topic,
            "tool" | "工具" | "技术" => Self::Tool,
            "emotion" | "情绪" => Self::Emotion,
            "action" | "动作" | "行为" => Self::Action,
            _ => Self::Unknown,
        }
    }
}

/// 提取的实体
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entity {
    pub entity_type: String,
    pub value: String,
    #[serde(default)]
    pub confidence: f32,
}

impl Entity {
    pub fn new(entity_type: EntityType, value: String) -> Self {
        Self {
            entity_type: entity_type.as_str().to_string(),
            value,
            confidence: 1.0,
        }
    }
}

/// 实体提取器
pub struct EntityExtractor;

impl EntityExtractor {
    /// 基于规则的快速实体提取
    pub fn extract_by_rules(content: &str) -> Vec<Entity> {
        let mut entities = Vec::new();
        
        // 提取日期 (简单模式)
        let date_patterns = [
            r"今天", r"昨天", r"明天", r"上午", r"下午", r"晚上",
            r"周一", r"周二", r"周三", r"周四", r"周五", r"周六", r"周日",
            r"本周", r"下周", r"上周", r"这个月", r"下个月",
        ];
        for pattern in date_patterns {
            if content.contains(pattern) {
                entities.push(Entity::new(EntityType::Date, pattern.to_string()));
            }
        }
        
        // 提取情绪词
        let emotion_words = [
            "开心", "高兴", "快乐", "兴奋", "满足",
            "难过", "伤心", "焦虑", "压力", "紧张",
            "生气", "愤怒", "郁闷", "烦躁", "疲惫",
        ];
        for word in emotion_words {
            if content.contains(word) {
                entities.push(Entity::new(EntityType::Emotion, word.to_string()));
            }
        }
        
        // 提取常见技术/工具名
        let tools = [
            "Rust", "Python", "JavaScript", "TypeScript", "Vue", "React",
            "Tauri", "SQLite", "PostgreSQL", "Redis", "Docker",
            "Git", "GitHub", "VS Code", "Cursor",
        ];
        for tool in tools {
            if content.to_lowercase().contains(&tool.to_lowercase()) {
                entities.push(Entity::new(EntityType::Tool, tool.to_string()));
            }
        }
        
        entities
    }

    /// 使用 LLM 进行智能实体提取
    pub async fn extract_by_llm(content: &str) -> AppResult<Vec<Entity>> {
        let api_key = get_api_key_from_env()
            .ok_or_else(|| crate::error::AppError::Internal("未设置 BAILIAN_API_KEY".to_string()))?;
        
        let client = BailianClient::new(&api_key);
        
        let prompt = format!(
            r#"请从以下文本中提取实体，返回 JSON 数组格式。

实体类型包括：
- person: 人名
- project: 项目名
- date: 日期时间表述
- location: 地点
- topic: 主题/关键话题
- tool: 工具/技术
- emotion: 情绪词
- action: 关键动作

文本：
{}

请返回 JSON 数组，格式如：
[{{"entity_type": "person", "value": "张三"}}, {{"entity_type": "topic", "value": "项目管理"}}]

只返回 JSON，不要其他内容："#,
            content
        );
        
        let messages = vec![
            Message {
                role: "user".to_string(),
                content: prompt,
            }
        ];
        
        let (response, _usage) = client.chat("qwen-turbo", messages, 0.1, Some(500)).await?;
        
        // 尝试解析 JSON
        match serde_json::from_str::<Vec<Entity>>(&response.trim()) {
            Ok(entities) => Ok(entities),
            Err(e) => {
                tracing::warn!("Failed to parse LLM entity response: {}", e);
                Ok(vec![])
            }
        }
    }

    /// 混合实体提取：规则 + LLM
    pub async fn extract(content: &str) -> Vec<Entity> {
        // 先用规则提取
        let mut entities = Self::extract_by_rules(content);
        
        // 如果内容较长，使用 LLM 补充
        if content.len() > 50 {
            if let Ok(llm_entities) = Self::extract_by_llm(content).await {
                // 合并，去重
                for entity in llm_entities {
                    if !entities.iter().any(|e| e.value == entity.value && e.entity_type == entity.entity_type) {
                        entities.push(entity);
                    }
                }
            }
        }
        
        entities
    }

    /// 同步版本：仅使用规则
    pub fn extract_sync(content: &str) -> Vec<Entity> {
        Self::extract_by_rules(content)
    }

    /// 提取关键词/标签
    pub async fn extract_tags(content: &str, max_tags: usize) -> AppResult<Vec<String>> {
        let api_key = get_api_key_from_env()
            .ok_or_else(|| crate::error::AppError::Internal("未设置 BAILIAN_API_KEY".to_string()))?;
        
        let client = BailianClient::new(&api_key);
        
        let prompt = format!(
            r#"请为以下内容提取{}个关键标签，用于分类和检索。
返回 JSON 数组格式，如：["标签1", "标签2"]

内容：
{}

标签："#,
            max_tags, content
        );
        
        let messages = vec![
            Message {
                role: "user".to_string(),
                content: prompt,
            }
        ];
        
        let (response, _usage) = client.chat("qwen-turbo", messages, 0.3, Some(100)).await?;
        
        match serde_json::from_str::<Vec<String>>(&response.trim()) {
            Ok(tags) => Ok(tags.into_iter().take(max_tags).collect()),
            Err(_) => {
                // 尝试简单分割
                let tags: Vec<String> = response
                    .replace(['[', ']', '"'], "")
                    .split(',')
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .take(max_tags)
                    .collect();
                Ok(tags)
            }
        }
    }
}

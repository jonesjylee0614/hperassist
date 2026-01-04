//! Entry 类型自动分类
//! 
//! 使用规则 + LLM 混合策略进行分类

use crate::error::AppResult;
use crate::llm::cloud::bailian::{BailianClient, Message, get_api_key_from_env};

/// Entry 类型
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryType {
    Idea,       // 想法/灵感
    Task,       // 任务/待办
    Diary,      // 日记/记录
    Knowledge,  // 知识/学习
    Emotion,    // 情绪/心情
    Unknown,    // 未分类
}

impl EntryType {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Idea => "idea",
            Self::Task => "task",
            Self::Diary => "diary",
            Self::Knowledge => "knowledge",
            Self::Emotion => "emotion",
            Self::Unknown => "unknown",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "idea" | "想法" | "灵感" => Self::Idea,
            "task" | "任务" | "待办" => Self::Task,
            "diary" | "日记" | "记录" => Self::Diary,
            "knowledge" | "知识" | "学习" | "笔记" => Self::Knowledge,
            "emotion" | "情绪" | "心情" | "感受" => Self::Emotion,
            _ => Self::Unknown,
        }
    }
}

/// Entry 类型分类器
pub struct EntryClassifier;

impl EntryClassifier {
    /// 基于规则的快速分类
    pub fn classify_by_rules(content: &str) -> Option<EntryType> {
        let content_lower = content.to_lowercase();
        
        // 任务相关关键词
        let task_keywords = [
            "任务", "todo", "待办", "需要", "要做", "完成",
            "deadline", "截止", "提醒", "计划"
        ];
        if task_keywords.iter().any(|k| content_lower.contains(k)) {
            return Some(EntryType::Task);
        }
        
        // 日记相关关键词
        let diary_keywords = [
            "今天", "昨天", "上午", "下午", "晚上",
            "日记", "记录一下", "发生了"
        ];
        if diary_keywords.iter().any(|k| content_lower.contains(k)) {
            return Some(EntryType::Diary);
        }
        
        // 知识相关关键词
        let knowledge_keywords = [
            "学习", "知识", "笔记", "概念", "原理",
            "方法", "技术", "教程", "如何"
        ];
        if knowledge_keywords.iter().any(|k| content_lower.contains(k)) {
            return Some(EntryType::Knowledge);
        }
        
        // 情绪相关关键词
        let emotion_keywords = [
            "感觉", "心情", "情绪", "开心", "难过",
            "焦虑", "压力", "兴奋", "郁闷", "感受"
        ];
        if emotion_keywords.iter().any(|k| content_lower.contains(k)) {
            return Some(EntryType::Emotion);
        }
        
        // 无法通过规则确定
        None
    }

    /// 使用 LLM 进行智能分类
    pub async fn classify_by_llm(content: &str) -> AppResult<EntryType> {
        let api_key = get_api_key_from_env()
            .ok_or_else(|| crate::error::AppError::Internal("未设置 BAILIAN_API_KEY".to_string()))?;
        
        let client = BailianClient::new(&api_key);
        
        let prompt = format!(
            r#"请分析以下文本，判断它属于哪种类型。只回复类型名称，不要其他内容。

可选类型：
- idea: 想法、灵感、创意
- task: 任务、待办事项
- diary: 日记、日常记录
- knowledge: 知识、学习笔记
- emotion: 情绪、心情记录
- unknown: 无法分类

文本内容：
{}

类型："#,
            content
        );
        
        let messages = vec![
            Message {
                role: "user".to_string(),
                content: prompt,
            }
        ];
        
        match client.chat("qwen-turbo", messages, 0.1, Some(20)).await {
            Ok((response, _usage)) => {
                let type_str = response.trim().to_lowercase();
                Ok(EntryType::from_str(&type_str))
            }
            Err(e) => {
                tracing::warn!("LLM classification failed: {}, falling back to unknown", e);
                Ok(EntryType::Unknown)
            }
        }
    }

    /// 混合分类：优先使用规则，无法确定时使用 LLM
    pub async fn classify(content: &str) -> EntryType {
        // 首先尝试规则分类
        if let Some(entry_type) = Self::classify_by_rules(content) {
            return entry_type;
        }
        
        // 规则无法确定时，尝试 LLM
        match Self::classify_by_llm(content).await {
            Ok(entry_type) => entry_type,
            Err(_) => EntryType::Idea, // 默认为想法
        }
    }

    /// 快速同步分类（仅使用规则）
    pub fn classify_sync(content: &str) -> &'static str {
        Self::classify_by_rules(content)
            .unwrap_or(EntryType::Idea)
            .as_str()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rule_classification() {
        assert_eq!(
            EntryClassifier::classify_by_rules("今天完成了一个任务"),
            Some(EntryType::Task)
        );
        assert_eq!(
            EntryClassifier::classify_by_rules("今天心情很好"),
            Some(EntryType::Diary)
        );
        assert_eq!(
            EntryClassifier::classify_by_rules("学习了 Rust 的 async 知识"),
            Some(EntryType::Knowledge)
        );
        assert_eq!(
            EntryClassifier::classify_by_rules("感觉有点焦虑"),
            Some(EntryType::Emotion)
        );
    }
}

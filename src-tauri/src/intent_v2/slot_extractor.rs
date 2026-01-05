//! 槽位提取器
//!
//! 从用户输入中提取结构化槽位信息

use std::collections::HashMap;
use serde::Deserialize;

use super::prompt_templates::{SlotExtractPrompt, SlotSchema};
use crate::conversation::types::{MissingSlot, SlotSource, SlotValue};
use crate::error::{AppError, AppResult};
use crate::llm::cloud::bailian::{BailianClient, Message, get_api_key_from_env};

/// 槽位提取结果
#[derive(Debug, Clone)]
pub struct SlotExtractionResult {
    /// 提取的槽位
    pub slots: HashMap<String, SlotValue>,
    /// 缺失的必填槽位
    pub missing_slots: Vec<MissingSlot>,
    /// 值不确定的槽位
    pub ambiguous_slots: Vec<String>,
}

/// LLM 返回的槽位提取结果
#[derive(Debug, Deserialize)]
struct LLMSlotResult {
    slots: HashMap<String, LLMSlotValue>,
    #[serde(default)]
    missing_required: Vec<String>,
    #[serde(default)]
    ambiguous_slots: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct LLMSlotValue {
    value: serde_json::Value,
    #[serde(default = "default_confidence")]
    confidence: f32,
    #[serde(default = "default_source")]
    source: String,
}

fn default_confidence() -> f32 {
    0.8
}

fn default_source() -> String {
    "extracted".to_string()
}

/// 槽位提取器
pub struct SlotExtractor {
    model: String,
}

impl SlotExtractor {
    pub fn new() -> Self {
        Self {
            model: "qwen-plus".to_string(),
        }
    }

    pub fn with_model(model: &str) -> Self {
        Self {
            model: model.to_string(),
        }
    }

    /// 提取槽位
    pub async fn extract(
        &self,
        input: &str,
        schema: &SlotSchema,
    ) -> AppResult<SlotExtractionResult> {
        // 先尝试规则提取
        let mut result = self.extract_by_rules(input, schema);

        // 如果有缺失的必填槽位，使用 LLM 补充提取
        if !result.missing_slots.is_empty() {
            if let Ok(llm_result) = self.extract_with_llm(input, schema).await {
                // 合并结果
                for (key, value) in llm_result.slots {
                    if !result.slots.contains_key(&key) {
                        result.slots.insert(key, value);
                    }
                }
                // 更新缺失槽位
                result.missing_slots.retain(|s| !result.slots.contains_key(&s.name));
                result.ambiguous_slots = llm_result.ambiguous_slots;
            }
        }

        Ok(result)
    }

    /// 规则提取
    fn extract_by_rules(&self, input: &str, schema: &SlotSchema) -> SlotExtractionResult {
        let mut slots = HashMap::new();
        let mut missing_slots = Vec::new();

        for slot_def in &schema.slots {
            let value = match slot_def.name.as_str() {
                "title" | "content" | "query" => self.extract_main_content(input, schema),
                "due_time" | "start_time" => self.extract_time(input),
                "reminder" => self.extract_reminder(input),
                "priority" => self.extract_priority(input),
                "type" => self.extract_type(input, &schema.domain),
                _ => None,
            };

            if let Some(v) = value {
                slots.insert(
                    slot_def.name.clone(),
                    SlotValue {
                        value: v,
                        confidence: 0.85,
                        source: SlotSource::Extracted,
                    },
                );
            } else if slot_def.required {
                missing_slots.push(MissingSlot {
                    name: slot_def.name.clone(),
                    is_required: true,
                    description: slot_def.description.clone(),
                    default_value: slot_def.default.as_ref().map(|d| serde_json::Value::String(d.clone())),
                });
            } else if let Some(default) = &slot_def.default {
                slots.insert(
                    slot_def.name.clone(),
                    SlotValue {
                        value: serde_json::Value::String(default.clone()),
                        confidence: 1.0,
                        source: SlotSource::Default,
                    },
                );
            }
        }

        SlotExtractionResult {
            slots,
            missing_slots,
            ambiguous_slots: Vec::new(),
        }
    }

    /// 提取主要内容（标题/内容/查询）
    fn extract_main_content(&self, input: &str, _schema: &SlotSchema) -> Option<serde_json::Value> {
        // 移除命令前缀
        let prefixes = [
            "创建任务", "添加任务", "新建任务",
            "记录", "记一下", "备注",
            "搜索", "查找", "查询",
            "帮我", "请",
        ];

        let mut content = input.to_string();
        for prefix in prefixes {
            content = content.replace(prefix, "");
        }

        // 移除时间相关词
        let time_patterns = [
            "今天", "明天", "后天", "下周", "下个月",
            "早上", "上午", "中午", "下午", "晚上",
            "一会", "等会", "待会", "马上",
        ];
        for pattern in time_patterns {
            content = content.replace(pattern, "");
        }

        let content = content.trim().to_string();
        if content.is_empty() {
            None
        } else {
            Some(serde_json::Value::String(content))
        }
    }

    /// 提取时间
    fn extract_time(&self, input: &str) -> Option<serde_json::Value> {
        // 简单的时间模式匹配
        let time_patterns = [
            (r"今天\s*(\d{1,2}[点:：]\d{0,2})?", "today"),
            (r"明天\s*(\d{1,2}[点:：]\d{0,2})?", "tomorrow"),
            (r"后天", "day_after_tomorrow"),
            (r"下周一", "next_monday"),
            (r"下周二", "next_tuesday"),
            (r"下周三", "next_wednesday"),
            (r"下周四", "next_thursday"),
            (r"下周五", "next_friday"),
            (r"(\d{1,2})[点:：](\d{0,2})", "specific_time"),
            (r"一会", "soon"),
            (r"等会", "soon"),
            (r"马上", "now"),
        ];

        for (pattern, _label) in time_patterns {
            if let Ok(regex) = regex::Regex::new(pattern) {
                if let Some(captures) = regex.captures(input) {
                    // 简化处理，返回原始匹配文本
                    let matched = captures.get(0).map(|m| m.as_str().to_string());
                    if let Some(m) = matched {
                        return Some(serde_json::Value::String(m));
                    }
                }
            }
        }

        None
    }

    /// 提取提醒设置
    fn extract_reminder(&self, input: &str) -> Option<serde_json::Value> {
        let patterns = [
            (r"提前\s*(\d+)\s*分钟", "minutes"),
            (r"提前\s*(\d+)\s*小时", "hours"),
            (r"(\d+)\s*分钟\s*提醒", "minutes"),
            (r"提醒我", "default"),
        ];

        for (pattern, _unit) in patterns {
            if let Ok(regex) = regex::Regex::new(pattern) {
                if regex.is_match(input) {
                    if let Some(captures) = regex.captures(input) {
                        let matched = captures.get(0).map(|m| m.as_str().to_string());
                        if let Some(m) = matched {
                            return Some(serde_json::Value::String(m));
                        }
                    }
                }
            }
        }

        None
    }

    /// 提取优先级
    fn extract_priority(&self, input: &str) -> Option<serde_json::Value> {
        let input_lower = input.to_lowercase();
        if input_lower.contains("紧急") || input_lower.contains("重要") || input_lower.contains("优先") {
            Some(serde_json::Value::String("高".to_string()))
        } else if input_lower.contains("不急") || input_lower.contains("低优先") {
            Some(serde_json::Value::String("低".to_string()))
        } else {
            None
        }
    }

    /// 提取类型
    fn extract_type(&self, input: &str, domain: &str) -> Option<serde_json::Value> {
        match domain {
            "note" => {
                if input.contains("想法") || input.contains("灵感") {
                    Some(serde_json::Value::String("想法".to_string()))
                } else if input.contains("日记") {
                    Some(serde_json::Value::String("日记".to_string()))
                } else if input.contains("知识") || input.contains("学习") {
                    Some(serde_json::Value::String("知识".to_string()))
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    /// 使用 LLM 提取槽位
    async fn extract_with_llm(&self, input: &str, schema: &SlotSchema) -> AppResult<SlotExtractionResult> {
        let api_key = get_api_key_from_env()
            .ok_or_else(|| AppError::Internal("未设置 BAILIAN_API_KEY".to_string()))?;

        let client = BailianClient::new(&api_key);
        let prompt = SlotExtractPrompt::generate(input, &schema.domain, &schema.action, schema);

        let messages = vec![Message {
            role: "user".to_string(),
            content: prompt,
        }];

        let (response, _) = client.chat(&self.model, messages, 0.1, Some(500)).await?;

        // 解析响应
        let json_str = self.extract_json(&response);
        let llm_result: LLMSlotResult = serde_json::from_str(&json_str).map_err(|e| {
            AppError::Internal(format!("Failed to parse slot extraction: {}", e))
        })?;

        // 转换结果
        let slots: HashMap<String, SlotValue> = llm_result
            .slots
            .into_iter()
            .map(|(k, v)| {
                let source = match v.source.as_str() {
                    "extracted" => SlotSource::Extracted,
                    "inferred" => SlotSource::Inferred,
                    "default" => SlotSource::Default,
                    _ => SlotSource::Extracted,
                };
                (
                    k,
                    SlotValue {
                        value: v.value,
                        confidence: v.confidence,
                        source,
                    },
                )
            })
            .collect();

        let missing_slots: Vec<MissingSlot> = llm_result
            .missing_required
            .into_iter()
            .map(|name| {
                let def = schema.slots.iter().find(|s| s.name == name);
                MissingSlot {
                    name: name.clone(),
                    is_required: true,
                    description: def.map(|d| d.description.clone()).unwrap_or(name),
                    default_value: def.and_then(|d| d.default.as_ref().map(|v| serde_json::Value::String(v.clone()))),
                }
            })
            .collect();

        Ok(SlotExtractionResult {
            slots,
            missing_slots,
            ambiguous_slots: llm_result.ambiguous_slots,
        })
    }

    fn extract_json(&self, response: &str) -> String {
        if let Some(start) = response.find('{') {
            if let Some(end) = response.rfind('}') {
                return response[start..=end].to_string();
            }
        }
        response.to_string()
    }
}

impl Default for SlotExtractor {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_main_content() {
        let extractor = SlotExtractor::new();
        let schema = SlotSchema::task_create();

        let content = extractor.extract_main_content("创建任务 跑步", &schema);
        assert!(content.is_some());
        assert_eq!(content.unwrap().as_str().unwrap(), "跑步");
    }

    #[test]
    fn test_extract_time() {
        let extractor = SlotExtractor::new();

        assert!(extractor.extract_time("今天").is_some());
        assert!(extractor.extract_time("明天 10:00").is_some());
        assert!(extractor.extract_time("一会").is_some());
        assert!(extractor.extract_time("跑步").is_none());
    }

    #[test]
    fn test_extract_priority() {
        let extractor = SlotExtractor::new();

        let high = extractor.extract_priority("紧急任务");
        assert!(high.is_some());
        assert_eq!(high.unwrap().as_str().unwrap(), "高");

        let low = extractor.extract_priority("不急的事");
        assert!(low.is_some());
        assert_eq!(low.unwrap().as_str().unwrap(), "低");
    }

    #[test]
    fn test_extract_by_rules() {
        let extractor = SlotExtractor::new();
        let schema = SlotSchema::task_create();

        let result = extractor.extract_by_rules("创建任务 明天跑步", &schema);
        
        // 应该提取到标题
        assert!(result.slots.contains_key("title"));
        // 应该提取到时间
        assert!(result.slots.contains_key("due_time"));
    }
}


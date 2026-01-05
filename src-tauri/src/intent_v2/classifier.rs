//! 意图分类器 V2
//!
//! 使用 LLM 进行意图分类，支持：
//! - 置信度评估
//! - 多候选输出
//! - 澄清需求判断

use std::collections::HashMap;
use serde::Deserialize;

use super::prompt_templates::{IntentClassifyPrompt, SlotSchema};
use super::slot_extractor::SlotExtractor;
use crate::conversation::{IntentV2, IntentDomain, IntentAction, IntentCandidate, SlotValue, SlotSource, MissingSlot};
use crate::error::{AppError, AppResult};
use crate::llm::cloud::bailian::{BailianClient, Message, get_api_key_from_env};

/// 意图分类器配置
#[derive(Debug, Clone)]
pub struct ClassifierConfig {
    /// 使用的模型
    pub model: String,
    /// 温度
    pub temperature: f32,
    /// 最大 token
    pub max_tokens: i32,
    /// 是否启用槽位提取
    pub enable_slot_extraction: bool,
    /// 置信度阈值（低于此值触发澄清）
    pub confidence_threshold: f32,
}

impl Default for ClassifierConfig {
    fn default() -> Self {
        Self {
            model: "qwen-plus".to_string(),
            temperature: 0.1,
            max_tokens: 1000,
            enable_slot_extraction: true,
            confidence_threshold: 0.75,
        }
    }
}

/// LLM 返回的意图分类结果
#[derive(Debug, Clone, Deserialize)]
struct LLMClassifyResult {
    domain: String,
    action: String,
    confidence: f32,
    reasoning: Option<String>,
    #[serde(default)]
    is_statement: bool,
    #[serde(default)]
    needs_clarification: bool,
    #[serde(default)]
    clarification_reasons: Vec<String>,
    #[serde(default)]
    extracted_slots: HashMap<String, serde_json::Value>,
    #[serde(default)]
    missing_required_slots: Vec<String>,
    #[serde(default)]
    candidates: Vec<LLMCandidate>,
}

#[derive(Debug, Clone, Deserialize)]
struct LLMCandidate {
    domain: String,
    action: String,
    confidence: f32,
}

/// 意图分类器
pub struct IntentClassifierV2 {
    config: ClassifierConfig,
    slot_extractor: SlotExtractor,
}

impl IntentClassifierV2 {
    pub fn new() -> Self {
        Self {
            config: ClassifierConfig::default(),
            slot_extractor: SlotExtractor::new(),
        }
    }

    pub fn with_config(config: ClassifierConfig) -> Self {
        Self {
            config,
            slot_extractor: SlotExtractor::new(),
        }
    }

    /// 分类用户输入
    pub async fn classify(&self, input: &str, context: Option<&str>) -> AppResult<IntentV2> {
        let start_time = std::time::Instant::now();
        let trace_id = uuid::Uuid::new_v4().to_string();

        // 1. 先尝试规则匹配（快速路径）
        if let Some(intent) = self.try_rule_match(input, &trace_id) {
            return Ok(intent);
        }

        // 2. 使用 LLM 分类
        let llm_result = self.classify_with_llm(input, context).await?;

        // 3. 转换为 IntentV2
        let mut intent = self.convert_llm_result(llm_result, input, &trace_id);

        // 4. 槽位提取（如果需要）
        if self.config.enable_slot_extraction && intent.action.is_write_operation() {
            let schema = SlotSchema::get(
                &self.domain_to_string(&intent.domain),
                &self.action_to_string(&intent.action),
            );
            
            if let Some(schema) = schema {
                let extracted = self.slot_extractor.extract(input, &schema).await?;
                intent.slots = extracted.slots;
                intent.missing_slots = extracted.missing_slots;
            }
        }

        // 5. 应用 Guard 规则
        self.apply_guards(&mut intent);

        intent.classify_duration_ms = start_time.elapsed().as_millis() as u64;

        Ok(intent)
    }

    /// 规则匹配（快速路径）
    fn try_rule_match(&self, input: &str, trace_id: &str) -> Option<IntentV2> {
        let input_lower = input.to_lowercase();

        // 显式命令模式
        let explicit_patterns = [
            (r"^创建任务", IntentDomain::Task, IntentAction::Create, 0.95),
            (r"^添加任务", IntentDomain::Task, IntentAction::Create, 0.95),
            (r"^新建任务", IntentDomain::Task, IntentAction::Create, 0.95),
            (r"^完成任务", IntentDomain::Task, IntentAction::Complete, 0.90),
            (r"^删除任务", IntentDomain::Task, IntentAction::Delete, 0.90),
            (r"^列出任务", IntentDomain::Task, IntentAction::List, 0.90),
            (r"^查看任务", IntentDomain::Task, IntentAction::List, 0.90),
            (r"^搜索", IntentDomain::Search, IntentAction::Query, 0.90),
            (r"^查找", IntentDomain::Search, IntentAction::Query, 0.90),
            (r"^记录", IntentDomain::Note, IntentAction::Create, 0.85),
            (r"^记一下", IntentDomain::Note, IntentAction::Create, 0.85),
        ];

        for (pattern, domain, action, confidence) in explicit_patterns {
            if regex::Regex::new(pattern)
                .map(|r| r.is_match(&input_lower))
                .unwrap_or(false)
            {
                let mut intent = IntentV2::default();
                intent.id = uuid::Uuid::new_v4().to_string();
                intent.trace_id = trace_id.to_string();
                intent.domain = domain;
                intent.action = action;
                intent.confidence = confidence;
                intent.original_input = input.to_string();
                intent.needs_disambiguation = false;

                // 提取内容
                let content = self.extract_content_from_command(input);
                if !content.is_empty() {
                    intent.slots.insert(
                        "title".to_string(),
                        SlotValue {
                            value: serde_json::Value::String(content.clone()),
                            confidence: 0.90,
                            source: SlotSource::Extracted,
                        },
                    );
                } else {
                    intent.missing_slots.push(MissingSlot {
                        name: "title".to_string(),
                        is_required: true,
                        description: "任务内容".to_string(),
                        default_value: None,
                    });
                }

                return Some(intent);
            }
        }

        None
    }

    /// 使用 LLM 分类
    async fn classify_with_llm(
        &self,
        input: &str,
        context: Option<&str>,
    ) -> AppResult<LLMClassifyResult> {
        let api_key = get_api_key_from_env()
            .ok_or_else(|| AppError::Internal("未设置 BAILIAN_API_KEY".to_string()))?;

        let client = BailianClient::new(&api_key);
        let prompt = IntentClassifyPrompt::generate(input, context);

        let messages = vec![Message {
            role: "user".to_string(),
            content: prompt,
        }];

        let (response, _) = client
            .chat(&self.config.model, messages, self.config.temperature, Some(self.config.max_tokens))
            .await?;

        // 解析 JSON
        let json_str = self.extract_json(&response);
        serde_json::from_str(&json_str).map_err(|e| {
            tracing::warn!("Failed to parse LLM response: {}, raw: {}", e, response);
            AppError::Internal(format!("Failed to parse intent: {}", e))
        })
    }

    /// 转换 LLM 结果为 IntentV2
    fn convert_llm_result(
        &self,
        result: LLMClassifyResult,
        input: &str,
        trace_id: &str,
    ) -> IntentV2 {
        let domain = self.parse_domain(&result.domain);
        let action = self.parse_action(&result.action);

        // 转换候选
        let candidates = if result.candidates.is_empty() {
            None
        } else {
            Some(
                result
                    .candidates
                    .into_iter()
                    .map(|c| IntentCandidate {
                        domain: self.parse_domain(&c.domain),
                        action: self.parse_action(&c.action),
                        confidence: c.confidence,
                        reasoning: String::new(),
                    })
                    .collect(),
            )
        };

        // 转换槽位
        let slots: HashMap<String, SlotValue> = result
            .extracted_slots
            .into_iter()
            .map(|(k, v)| {
                (
                    k,
                    SlotValue {
                        value: v,
                        confidence: 0.8,
                        source: SlotSource::Extracted,
                    },
                )
            })
            .collect();

        // 转换缺失槽位
        let missing_slots: Vec<MissingSlot> = result
            .missing_required_slots
            .into_iter()
            .map(|name| MissingSlot {
                name: name.clone(),
                is_required: true,
                description: self.get_slot_description(&name),
                default_value: None,
            })
            .collect();

        IntentV2 {
            id: uuid::Uuid::new_v4().to_string(),
            trace_id: trace_id.to_string(),
            domain,
            action,
            object: None,
            slots,
            missing_slots,
            confidence: result.confidence,
            needs_disambiguation: result.needs_clarification,
            disambiguation_reasons: result.clarification_reasons,
            candidates,
            original_input: input.to_string(),
            reasoning: result.reasoning,
            classify_duration_ms: 0,
        }
    }

    /// 应用 Guard 规则
    fn apply_guards(&self, intent: &mut IntentV2) {
        // 规则 1: 低置信度
        if intent.confidence < self.config.confidence_threshold {
            intent.needs_disambiguation = true;
            if !intent.disambiguation_reasons.contains(&"low_confidence".to_string()) {
                intent.disambiguation_reasons.push("low_confidence".to_string());
            }
        }

        // 规则 2: 多候选冲突
        if let Some(candidates) = &intent.candidates {
            if candidates.len() >= 2 {
                let diff = candidates[0].confidence - candidates[1].confidence;
                if diff < 0.15 {
                    intent.needs_disambiguation = true;
                    if !intent.disambiguation_reasons.contains(&"multi_intent".to_string()) {
                        intent.disambiguation_reasons.push("multi_intent".to_string());
                    }
                }
            }
        }

        // 规则 3: 写入操作缺必填槽
        if intent.action.is_write_operation() {
            if intent.missing_slots.iter().any(|s| s.is_required) {
                intent.needs_disambiguation = true;
                if !intent.disambiguation_reasons.contains(&"missing_slots".to_string()) {
                    intent.disambiguation_reasons.push("missing_slots".to_string());
                }
            }
        }

        // 规则 4: 陈述句检测
        if self.is_statement(&intent.original_input) && !matches!(intent.domain, IntentDomain::Chat)
        {
            intent.needs_disambiguation = true;
            if !intent.disambiguation_reasons.contains(&"statement_ambiguous".to_string()) {
                intent.disambiguation_reasons.push("statement_ambiguous".to_string());
            }
        }
    }

    /// 检测陈述句
    fn is_statement(&self, input: &str) -> bool {
        let patterns = [
            "一会", "等会", "待会", "马上", "有点", "感觉", "好像", "可能", "想", "要",
        ];
        patterns.iter().any(|p| input.contains(p))
    }

    /// 从命令中提取内容
    fn extract_content_from_command(&self, input: &str) -> String {
        let prefixes = [
            "创建任务",
            "添加任务",
            "新建任务",
            "完成任务",
            "删除任务",
            "搜索",
            "查找",
            "记录",
            "记一下",
        ];

        let mut result = input.to_string();
        for prefix in prefixes {
            result = result.replace(prefix, "");
        }
        result.trim().to_string()
    }

    /// 从 JSON 响应中提取 JSON 部分
    fn extract_json(&self, response: &str) -> String {
        // 尝试找到 JSON 块
        if let Some(start) = response.find('{') {
            if let Some(end) = response.rfind('}') {
                return response[start..=end].to_string();
            }
        }
        response.to_string()
    }

    fn parse_domain(&self, s: &str) -> IntentDomain {
        match s.to_lowercase().as_str() {
            "task" => IntentDomain::Task,
            "calendar" => IntentDomain::Calendar,
            "note" => IntentDomain::Note,
            "search" => IntentDomain::Search,
            "device" => IntentDomain::Device,
            "chat" => IntentDomain::Chat,
            _ => IntentDomain::Unknown,
        }
    }

    fn parse_action(&self, s: &str) -> IntentAction {
        match s.to_lowercase().as_str() {
            "create" => IntentAction::Create,
            "update" => IntentAction::Update,
            "delete" => IntentAction::Delete,
            "complete" => IntentAction::Complete,
            "list" => IntentAction::List,
            "query" => IntentAction::Query,
            "snooze" => IntentAction::Snooze,
            _ => IntentAction::None,
        }
    }

    fn domain_to_string(&self, domain: &IntentDomain) -> String {
        match domain {
            IntentDomain::Task => "task",
            IntentDomain::Calendar => "calendar",
            IntentDomain::Note => "note",
            IntentDomain::Entry => "entry",
            IntentDomain::Search => "search",
            IntentDomain::Device => "device",
            IntentDomain::System => "system",
            IntentDomain::Chat => "chat",
            IntentDomain::Unknown => "unknown",
        }
        .to_string()
    }

    fn action_to_string(&self, action: &IntentAction) -> String {
        match action {
            IntentAction::Create => "create",
            IntentAction::Update => "update",
            IntentAction::Delete => "delete",
            IntentAction::Complete => "complete",
            IntentAction::List => "list",
            IntentAction::Query => "query",
            IntentAction::Snooze => "snooze",
            IntentAction::None => "none",
        }
        .to_string()
    }

    fn get_slot_description(&self, slot_name: &str) -> String {
        match slot_name {
            "title" => "标题/内容".to_string(),
            "due_time" => "截止时间".to_string(),
            "reminder" => "提醒时间".to_string(),
            "content" => "内容".to_string(),
            "query" => "搜索关键词".to_string(),
            _ => slot_name.to_string(),
        }
    }
}

impl Default for IntentClassifierV2 {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rule_match_explicit_command() {
        let classifier = IntentClassifierV2::new();
        let trace_id = "test_trace";

        // 显式命令应该被规则匹配
        let result = classifier.try_rule_match("创建任务 跑步", trace_id);
        assert!(result.is_some());
        let intent = result.unwrap();
        assert_eq!(intent.domain, IntentDomain::Task);
        assert_eq!(intent.action, IntentAction::Create);
        assert!(intent.confidence >= 0.90);
    }

    #[test]
    fn test_rule_match_search() {
        let classifier = IntentClassifierV2::new();
        let trace_id = "test_trace";

        let result = classifier.try_rule_match("搜索 会议记录", trace_id);
        assert!(result.is_some());
        let intent = result.unwrap();
        assert_eq!(intent.domain, IntentDomain::Search);
        assert_eq!(intent.action, IntentAction::Query);
    }

    #[test]
    fn test_rule_match_statement_no_match() {
        let classifier = IntentClassifierV2::new();
        let trace_id = "test_trace";

        // 陈述句不应该被规则匹配
        let result = classifier.try_rule_match("一会跑步", trace_id);
        assert!(result.is_none());
    }

    #[test]
    fn test_is_statement() {
        let classifier = IntentClassifierV2::new();
        assert!(classifier.is_statement("一会跑步"));
        assert!(classifier.is_statement("有点累"));
        assert!(classifier.is_statement("想睡觉"));
        assert!(!classifier.is_statement("创建任务 跑步"));
    }

    #[test]
    fn test_extract_content() {
        let classifier = IntentClassifierV2::new();
        assert_eq!(classifier.extract_content_from_command("创建任务 跑步"), "跑步");
        assert_eq!(classifier.extract_content_from_command("搜索 会议"), "会议");
    }
}


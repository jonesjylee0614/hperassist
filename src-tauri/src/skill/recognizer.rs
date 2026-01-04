//! AI 意图识别器
//!
//! 实现两阶段路由：候选检索 -> LLM 精选

use std::sync::Arc;
use tokio::sync::RwLock;
use serde::Deserialize;

use super::registry::SkillRegistry;
use super::validator::ArgumentValidator;
use super::types::*;
use super::trace::TraceContext;
use crate::error::{AppError, AppResult};
use crate::llm::cloud::bailian::{BailianClient, Message, get_api_key_from_env};
use crate::config::ModelTierConfig;

/// AI 意图识别器
pub struct AIIntentRecognizer {
    /// Skill 注册表
    skill_registry: Arc<RwLock<SkillRegistry>>,

    /// 参数校验器
    argument_validator: ArgumentValidator,

    /// 模型配置
    model_config: ModelTierConfig,

    /// 最大修复重试次数
    max_repair_attempts: u32,

    /// 候选检索数量
    candidate_top_k: usize,
}

impl AIIntentRecognizer {
    /// 创建新的意图识别器
    pub fn new(skill_registry: Arc<RwLock<SkillRegistry>>) -> Self {
        Self {
            skill_registry,
            argument_validator: ArgumentValidator::new(),
            model_config: ModelTierConfig::default(),
            max_repair_attempts: 3,
            candidate_top_k: 10,
        }
    }

    /// 设置模型配置
    pub fn with_model_config(mut self, config: ModelTierConfig) -> Self {
        self.model_config = config;
        self
    }

    /// 设置最大修复次数
    pub fn with_max_repair_attempts(mut self, attempts: u32) -> Self {
        self.max_repair_attempts = attempts;
        self
    }

    /// 设置候选数量
    pub fn with_candidate_top_k(mut self, k: usize) -> Self {
        self.candidate_top_k = k;
        self
    }

    /// 识别用户意图（两阶段路由）
    pub async fn recognize(&self, input: &str, trace: &mut TraceContext) -> AppResult<SkillMatch> {
        trace.log("recognition_started", serde_json::json!({
            "input_length": input.len()
        }));

        // === 阶段 1: 检索候选 Skills ===
        let candidates = self.retrieve_candidates(input).await?;
        trace.log("candidates_retrieved", serde_json::json!({
            "count": candidates.len(),
            "candidates": candidates.iter().map(|c| &c.skill_id).collect::<Vec<_>>()
        }));

        if candidates.is_empty() {
            return self.fallback_to_conversation(input, trace);
        }

        // === 阶段 2: LLM 精选 + 参数提取 ===
        let match_result = self.select_and_extract(input, &candidates, trace).await?;
        trace.log("selection_completed", serde_json::json!({
            "selected_skill": &match_result.skill_id,
            "confidence": match_result.confidence
        }));

        // === 阶段 3: 参数校验与修复 ===
        let validated = self.validate_and_repair(match_result, trace).await?;
        trace.log("validation_completed", serde_json::json!({
            "passed": validated.validation_passed,
            "errors": &validated.validation_errors,
            "repair_attempts": validated.repair_attempts
        }));

        // === 阶段 4: 风险评估 ===
        let assessed = self.assess_risk(validated).await?;
        trace.log("risk_assessed", serde_json::json!({
            "requires_confirmation": assessed.requires_confirmation
        }));

        Ok(assessed)
    }

    /// 阶段 1: 检索候选（基于关键词/tags）
    async fn retrieve_candidates(&self, input: &str) -> AppResult<Vec<SkillCandidate>> {
        let registry = self.skill_registry.read().await;
        let all_skills = registry.list_enabled();

        let input_lower = input.to_lowercase();
        let mut scored_candidates: Vec<(String, f32, String)> = Vec::new();

        for skill in all_skills {
            let mut score = 0.0f32;
            let mut reason = String::new();

            // 检查别名匹配
            for alias in &skill.aliases {
                if input_lower.contains(&alias.to_lowercase()) {
                    score += 0.8;
                    reason = format!("别名匹配: {}", alias);
                    break;
                }
            }

            // 检查标签匹配
            for tag in &skill.tags {
                if input_lower.contains(&tag.to_lowercase()) {
                    score += 0.3;
                    if reason.is_empty() {
                        reason = format!("标签匹配: {}", tag);
                    }
                }
            }

            // 检查名称匹配
            if input_lower.contains(&skill.name.to_lowercase()) {
                score += 0.5;
                if reason.is_empty() {
                    reason = format!("名称匹配: {}", skill.name);
                }
            }

            // 检查简短描述中的关键词
            let desc_lower = skill.description_short.to_lowercase();
            let words: Vec<&str> = input_lower.split_whitespace().collect();
            for word in &words {
                if word.len() > 1 && desc_lower.contains(*word) {
                    score += 0.1;
                }
            }

            // 特殊规则匹配
            score += self.apply_special_rules(input, skill);

            if score > 0.0 {
                scored_candidates.push((skill.id.clone(), score, reason));
            }
        }

        // 按分数排序并取 Top-K
        scored_candidates.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

        let candidates: Vec<SkillCandidate> = scored_candidates
            .into_iter()
            .take(self.candidate_top_k)
            .map(|(skill_id, confidence, reasoning)| {
                SkillCandidate::new(skill_id, confidence, reasoning)
            })
            .collect();

        Ok(candidates)
    }

    /// 应用特殊规则
    fn apply_special_rules(&self, input: &str, skill: &Skill) -> f32 {
        let input_lower = input.to_lowercase();
        let mut score = 0.0;

        // 搜索相关
        if skill.id == "builtin.search" {
            if input_lower.starts_with('?')
                || input_lower.starts_with("搜索")
                || input_lower.starts_with("查找")
                || input_lower.starts_with("找")
            {
                score += 0.9;
            }
        }

        // 任务相关
        if skill.id == "builtin.list_tasks" {
            if input_lower.contains("任务")
                || input_lower.contains("待办")
                || input_lower.contains("todo")
            {
                if input_lower.contains("列表")
                    || input_lower.contains("有哪些")
                    || input_lower.contains("查看")
                {
                    score += 0.9;
                }
            }
        }

        if skill.id == "builtin.create_task" {
            if input_lower.contains("创建任务")
                || input_lower.contains("新任务")
                || input_lower.contains("添加任务")
            {
                score += 0.9;
            }
        }

        // 记录相关
        if skill.id == "builtin.create_entry" {
            if input_lower.starts_with("记录")
                || input_lower.starts_with("记")
                || input_lower.starts_with("笔记")
                || input_lower.starts_with("想法")
                || input_lower.starts_with("日记")
            {
                score += 0.8;
            }
        }

        // 帮助相关
        if skill.id == "builtin.help" {
            if input_lower == "帮助"
                || input_lower == "help"
                || input_lower == "?"
            {
                score += 1.0;
            }
        }

        // 设置相关
        if skill.id == "builtin.settings" {
            if input_lower.contains("设置") || input_lower.contains("配置") {
                score += 0.8;
            }
        }

        // 洞察相关
        if skill.id == "builtin.get_insights" {
            if input_lower.contains("总结")
                || input_lower.contains("洞察")
                || input_lower.contains("分析")
            {
                score += 0.8;
            }
        }

        score
    }

    /// 阶段 2: LLM 精选 + 参数提取
    async fn select_and_extract(
        &self,
        input: &str,
        candidates: &[SkillCandidate],
        trace: &mut TraceContext,
    ) -> AppResult<SkillMatch> {
        // 如果只有一个高置信度候选，直接使用
        if candidates.len() == 1 && candidates[0].confidence > 0.8 {
            return self.extract_arguments_for_skill(input, &candidates[0].skill_id, trace).await;
        }

        // 获取候选 Skills 的详细描述
        let registry = self.skill_registry.read().await;
        let skill_ids: Vec<String> = candidates.iter().map(|c| c.skill_id.clone()).collect();
        let detailed_prompt = registry.to_detailed_prompt(&skill_ids);
        drop(registry);

        // 选择模型
        let model = self.select_model(input.len(), candidates.len());

        // 构建 Prompt
        let prompt = self.build_selection_prompt(input, &detailed_prompt, candidates);

        // 调用 LLM
        let api_key = get_api_key_from_env().ok_or_else(|| {
            AppError::LLM("API Key 未配置".to_string())
        })?;

        let client = BailianClient::new(&api_key);
        let messages = vec![Message {
            role: "user".to_string(),
            content: prompt,
        }];

        trace.log("llm_request", serde_json::json!({
            "model": &model,
            "input_length": input.len()
        }));

        let (response, _) = client.chat(&model, messages, 0.3, Some(1000)).await
            .map_err(|e| AppError::LLM(e.to_string()))?;

        trace.log("llm_response", serde_json::json!({
            "response_length": response.len()
        }));

        // 解析响应
        self.parse_llm_response(&response, input, candidates, &trace.trace_id)
    }

    /// 选择模型
    fn select_model(&self, input_len: usize, candidate_count: usize) -> String {
        // 简单的启发式：输入短且候选少用快速模型
        if input_len < 50 && candidate_count <= 3 {
            self.model_config.basic.clone()
        } else if input_len < 200 && candidate_count <= 5 {
            self.model_config.standard.clone()
        } else {
            self.model_config.advanced.clone()
        }
    }

    /// 构建选择 Prompt
    fn build_selection_prompt(
        &self,
        input: &str,
        detailed_prompt: &str,
        candidates: &[SkillCandidate],
    ) -> String {
        let candidate_summary: String = candidates
            .iter()
            .map(|c| format!("- {} (初始置信度: {:.2})", c.skill_id, c.confidence))
            .collect::<Vec<_>>()
            .join("\n");

        format!(
            r#"你是一个意图识别助手。根据用户输入选择最合适的 Skill 并提取参数。

## 用户输入
"{}"

## 候选 Skills
{}

{}

## 输出格式（仅返回 JSON）
{{
  "skill_id": "选择的 Skill ID",
  "confidence": 0.0-1.0,
  "reasoning": "选择理由",
  "arguments": {{
    // 根据 Skill 的 args_schema 提取的参数
  }}
}}

注意：
1. 如果用户意图不明确，选择 builtin.conversation
2. confidence 表示你对选择的确信程度
3. arguments 必须符合 Skill 的参数 Schema
"#,
            input, candidate_summary, detailed_prompt
        )
    }

    /// 解析 LLM 响应
    fn parse_llm_response(
        &self,
        response: &str,
        _input: &str,
        candidates: &[SkillCandidate],
        trace_id: &str,
    ) -> AppResult<SkillMatch> {
        #[derive(Deserialize)]
        struct LLMResponse {
            skill_id: String,
            confidence: f32,
            reasoning: String,
            arguments: serde_json::Value,
        }

        // 尝试提取 JSON
        let json_str = extract_json(response);
        
        let parsed: LLMResponse = serde_json::from_str(&json_str).map_err(|e| {
            tracing::warn!("Failed to parse LLM response: {}, response: {}", e, response);
            AppError::LLM(format!("响应解析失败: {}", e))
        })?;

        // 验证 skill_id 是否在候选列表中
        let is_valid_skill = candidates.iter().any(|c| c.skill_id == parsed.skill_id)
            || parsed.skill_id == "builtin.conversation";

        let skill_id = if is_valid_skill {
            parsed.skill_id
        } else {
            // 回退到置信度最高的候选
            candidates.first()
                .map(|c| c.skill_id.clone())
                .unwrap_or_else(|| "builtin.conversation".to_string())
        };

        Ok(SkillMatch {
            trace_id: trace_id.to_string(),
            skill_id,
            arguments: parsed.arguments,
            confidence: parsed.confidence.clamp(0.0, 1.0),
            reasoning: parsed.reasoning,
            candidates: candidates.to_vec(),
            requires_confirmation: false,
            confirmation_prompt: None,
            validation_passed: false,
            validation_errors: Vec::new(),
            repair_attempts: 0,
        })
    }

    /// 为单个 Skill 提取参数
    async fn extract_arguments_for_skill(
        &self,
        input: &str,
        skill_id: &str,
        trace: &mut TraceContext,
    ) -> AppResult<SkillMatch> {
        let registry = self.skill_registry.read().await;
        let skill = registry.get(skill_id, None).ok_or_else(|| {
            AppError::NotFound(format!("Skill {} 不存在", skill_id))
        })?;

        // 简单的参数提取（基于规则）
        let arguments = self.rule_based_argument_extraction(input, skill);

        Ok(SkillMatch {
            trace_id: trace.trace_id.clone(),
            skill_id: skill_id.to_string(),
            arguments,
            confidence: 0.9,
            reasoning: "规则匹配".to_string(),
            candidates: vec![SkillCandidate::new(skill_id, 0.9, "规则匹配")],
            requires_confirmation: false,
            confirmation_prompt: None,
            validation_passed: false,
            validation_errors: Vec::new(),
            repair_attempts: 0,
        })
    }

    /// 基于规则的参数提取
    fn rule_based_argument_extraction(&self, input: &str, skill: &Skill) -> serde_json::Value {
        match skill.id.as_str() {
            "builtin.search" => {
                let query = input
                    .trim_start_matches('?')
                    .trim_start_matches("搜索")
                    .trim_start_matches("查找")
                    .trim_start_matches("找")
                    .trim();
                serde_json::json!({"query": query})
            }
            "builtin.create_entry" => {
                let content = input
                    .trim_start_matches("记录")
                    .trim_start_matches("记")
                    .trim_start_matches("笔记")
                    .trim_start_matches("想法")
                    .trim_start_matches("日记")
                    .trim_start_matches(':')
                    .trim_start_matches('：')
                    .trim();
                serde_json::json!({"content": content})
            }
            "builtin.create_task" => {
                let title = input
                    .replace("创建任务", "")
                    .replace("新任务", "")
                    .replace("添加任务", "")
                    .trim()
                    .to_string();
                serde_json::json!({"title": title})
            }
            "builtin.conversation" => {
                serde_json::json!({"message": input})
            }
            "builtin.help" => {
                serde_json::json!({})
            }
            "builtin.list_tasks" | "builtin.list_entries" | "builtin.get_insights" => {
                serde_json::json!({})
            }
            _ => serde_json::json!({})
        }
    }

    /// 阶段 3: 参数校验与修复
    async fn validate_and_repair(&self, mut result: SkillMatch, trace: &mut TraceContext) -> AppResult<SkillMatch> {
        let registry = self.skill_registry.read().await;
        let skill = registry.get(&result.skill_id, None).ok_or_else(|| {
            AppError::NotFound(format!("Skill {} 不存在", result.skill_id))
        })?;

        for attempt in 0..self.max_repair_attempts {
            let errors = self.argument_validator.validate(&skill.args_schema, &result.arguments);

            if errors.is_empty() {
                result.validation_passed = true;
                result.repair_attempts = attempt;
                return Ok(result);
            }

            result.validation_errors = errors.iter().map(|e| e.to_string()).collect();

            trace.log("validation_failed", serde_json::json!({
                "attempt": attempt,
                "errors": &result.validation_errors
            }));

            // 尝试 LLM 修复
            if let Ok(repaired) = self.repair_arguments(&skill.args_schema, &result.arguments, &errors).await {
                result.arguments = repaired;
            } else {
                break;
            }
        }

        result.validation_passed = false;
        result.repair_attempts = self.max_repair_attempts;
        Ok(result)
    }

    /// 修复参数
    async fn repair_arguments(
        &self,
        schema: &serde_json::Value,
        arguments: &serde_json::Value,
        errors: &[ValidationError],
    ) -> AppResult<serde_json::Value> {
        let api_key = get_api_key_from_env().ok_or_else(|| {
            AppError::LLM("API Key 未配置".to_string())
        })?;

        let client = BailianClient::new(&api_key);
        let prompt = self.argument_validator.generate_repair_prompt(schema, arguments, errors);

        let messages = vec![Message {
            role: "user".to_string(),
            content: prompt,
        }];

        let (response, _) = client.chat(&self.model_config.basic, messages, 0.2, Some(500)).await
            .map_err(|e| AppError::LLM(e.to_string()))?;

        let json_str = extract_json(&response);
        serde_json::from_str(&json_str).map_err(|e| AppError::LLM(format!("修复响应解析失败: {}", e)))
    }

    /// 阶段 4: 风险评估
    async fn assess_risk(&self, mut result: SkillMatch) -> AppResult<SkillMatch> {
        let registry = self.skill_registry.read().await;
        let skill = registry.get(&result.skill_id, None).ok_or_else(|| {
            AppError::NotFound(format!("Skill {} 不存在", result.skill_id))
        })?;

        match skill.risk_level {
            RiskLevel::R0 => {
                result.requires_confirmation = false;
            }
            RiskLevel::R1 => {
                result.requires_confirmation = false;
                // 记录审计日志（在执行时处理）
            }
            RiskLevel::R2 => {
                result.requires_confirmation = true;
                result.confirmation_prompt = Some(format!(
                    "即将执行「{}」，参数：{}。是否继续？",
                    skill.name,
                    serde_json::to_string(&result.arguments).unwrap_or_default()
                ));
            }
            RiskLevel::R3 => {
                result.requires_confirmation = true;
                result.confirmation_prompt = Some(format!(
                    "⚠️ 高风险操作「{}」需要确认。{}",
                    skill.name, skill.description_short
                ));
            }
        }

        Ok(result)
    }

    /// 回退到对话模式
    fn fallback_to_conversation(&self, input: &str, trace: &mut TraceContext) -> AppResult<SkillMatch> {
        trace.log("fallback_to_conversation", serde_json::json!({
            "reason": "no_candidates"
        }));

        Ok(SkillMatch {
            trace_id: trace.trace_id.clone(),
            skill_id: "builtin.conversation".to_string(),
            arguments: serde_json::json!({"message": input}),
            confidence: 0.5,
            reasoning: "无法识别具体意图，作为普通对话处理".to_string(),
            candidates: Vec::new(),
            requires_confirmation: false,
            confirmation_prompt: None,
            validation_passed: true,
            validation_errors: Vec::new(),
            repair_attempts: 0,
        })
    }
}

/// 从响应中提取 JSON
fn extract_json(response: &str) -> String {
    // 尝试找到 JSON 块
    let trimmed = response.trim();
    
    // 如果整个响应就是 JSON
    if trimmed.starts_with('{') && trimmed.ends_with('}') {
        return trimmed.to_string();
    }

    // 尝试从 markdown 代码块提取
    if let Some(start) = trimmed.find("```json") {
        if let Some(end) = trimmed[start..].find("```\n").or(trimmed[start..].rfind("```")) {
            let json_start = start + 7; // "```json".len()
            if end > 7 {
                return trimmed[json_start..start + end].trim().to_string();
            }
        }
    }

    // 尝试从普通代码块提取
    if let Some(start) = trimmed.find("```") {
        let after_start = &trimmed[start + 3..];
        if let Some(end) = after_start.find("```") {
            let content = &after_start[..end];
            // 跳过可能的语言标识
            if let Some(newline) = content.find('\n') {
                return content[newline..].trim().to_string();
            }
        }
    }

    // 尝试找到 { 和 } 包围的内容
    if let Some(start) = trimmed.find('{') {
        if let Some(end) = trimmed.rfind('}') {
            if end > start {
                return trimmed[start..=end].to_string();
            }
        }
    }

    trimmed.to_string()
}

// ============================================================================
// 测试
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skill::registry::create_shared_registry;

    #[tokio::test]
    async fn test_retrieve_candidates() {
        let registry = create_shared_registry();
        let recognizer = AIIntentRecognizer::new(registry);

        let candidates = recognizer.retrieve_candidates("搜索会议记录").await.unwrap();
        assert!(!candidates.is_empty());
        assert!(candidates.iter().any(|c| c.skill_id == "builtin.search"));
    }

    #[tokio::test]
    async fn test_retrieve_task_candidates() {
        let registry = create_shared_registry();
        let recognizer = AIIntentRecognizer::new(registry);

        let candidates = recognizer.retrieve_candidates("查看我的任务").await.unwrap();
        assert!(!candidates.is_empty());
        assert!(candidates.iter().any(|c| c.skill_id == "builtin.list_tasks"));
    }

    #[tokio::test]
    async fn test_fallback_to_conversation() {
        let registry = create_shared_registry();
        let recognizer = AIIntentRecognizer::new(registry);
        let mut trace = TraceContext::new();

        // 不相关的输入
        let candidates = recognizer.retrieve_candidates("今天天气真好").await.unwrap();
        if candidates.is_empty() {
            let result = recognizer.fallback_to_conversation("今天天气真好", &mut trace).unwrap();
            assert_eq!(result.skill_id, "builtin.conversation");
        }
    }

    #[test]
    fn test_extract_json() {
        let response = r#"```json
{"skill_id": "test", "confidence": 0.9}
```"#;
        let json = extract_json(response);
        assert!(json.contains("skill_id"));

        let response2 = r#"{"skill_id": "test"}"#;
        let json2 = extract_json(response2);
        assert!(json2.contains("skill_id"));
    }

    #[test]
    fn test_rule_based_extraction() {
        let registry = SkillRegistry::with_builtin_skills();
        let skill = registry.get("builtin.search", None).unwrap().clone();
        
        let recognizer = AIIntentRecognizer::new(Arc::new(RwLock::new(SkillRegistry::with_builtin_skills())));
        let args = recognizer.rule_based_argument_extraction("?会议记录", &skill);
        
        assert_eq!(args["query"], "会议记录");
    }
}


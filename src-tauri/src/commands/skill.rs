//! Skill 相关的 Tauri 命令
//!
//! 提供前端调用 Skill 系统的接口

use std::sync::Arc;
use tokio::sync::RwLock;
use tauri::State;
use serde::{Deserialize, Serialize};

use crate::error::AppResult;
use crate::skill::types::{
    SkillMatch, SkillResult, SkillCall, SkillBrief,
    Skill, CallerContext, SkillError,
};
use crate::skill::registry::{SkillRegistry, PromptFormat, create_shared_registry};
use crate::skill::recognizer::AIIntentRecognizer;
use crate::skill::executor::SkillExecutor;
use crate::skill::trace::TraceContext;

/// Skill 系统状态
pub struct SkillState {
    pub registry: Arc<RwLock<SkillRegistry>>,
    pub recognizer: Arc<AIIntentRecognizer>,
    pub executor: Arc<SkillExecutor>,
}

impl SkillState {
    pub fn new() -> Self {
        let registry = create_shared_registry();
        let recognizer = Arc::new(AIIntentRecognizer::new(Arc::clone(&registry)));
        let executor = Arc::new(SkillExecutor::new(Arc::clone(&registry)));

        Self {
            registry,
            recognizer,
            executor,
        }
    }
}

impl Default for SkillState {
    fn default() -> Self {
        Self::new()
    }
}

/// 识别用户意图的请求
#[derive(Debug, Deserialize)]
pub struct RecognizeRequest {
    /// 用户输入
    pub input: String,
    /// 安全等级
    pub security_level: Option<u8>,
}

/// 识别用户意图的响应
#[derive(Debug, Serialize)]
pub struct RecognizeResponse {
    /// 匹配结果
    pub match_result: SkillMatch,
    /// Trace ID
    pub trace_id: String,
}

/// 识别用户意图
#[tauri::command]
pub async fn recognize_skill(
    request: RecognizeRequest,
    skill_state: State<'_, SkillState>,
) -> AppResult<RecognizeResponse> {
    let mut trace = TraceContext::new();
    
    let match_result = skill_state.recognizer
        .recognize(&request.input, &mut trace)
        .await?;

    Ok(RecognizeResponse {
        trace_id: trace.trace_id.clone(),
        match_result,
    })
}

/// 执行 Skill 的请求
#[derive(Debug, Deserialize)]
pub struct ExecuteRequest {
    /// Skill ID
    pub skill_id: String,
    /// 参数
    pub arguments: serde_json::Value,
    /// Trace ID（可选，用于关联之前的识别）
    pub trace_id: Option<String>,
    /// 安全等级
    pub security_level: Option<u8>,
    /// 是否预演模式
    pub dry_run: Option<bool>,
    /// 幂等键
    pub idempotency_key: Option<String>,
}

/// 执行 Skill
#[tauri::command]
pub async fn execute_skill(
    request: ExecuteRequest,
    skill_state: State<'_, SkillState>,
) -> AppResult<SkillResult> {
    let mut trace = TraceContext::new();
    if let Some(tid) = request.trace_id {
        trace.trace_id = tid;
    }

    let mut call = SkillCall::new(&request.skill_id, request.arguments.clone())
        .with_trace_id(&trace.trace_id)
        .with_context(CallerContext::new("")
            .with_security_level(request.security_level.unwrap_or(1)));

    if let Some(dry_run) = request.dry_run {
        call = call.with_dry_run(dry_run);
    }

    if let Some(key) = request.idempotency_key {
        call = call.with_idempotency_key(key);
    }

    skill_state.executor.execute(call, &mut trace).await
}

/// 识别并执行（一体化接口）
#[tauri::command]
pub async fn recognize_and_execute(
    input: String,
    security_level: Option<u8>,
    skill_state: State<'_, SkillState>,
) -> AppResult<SkillResult> {
    let mut trace = TraceContext::new();

    // 识别意图
    let match_result = skill_state.recognizer
        .recognize(&input, &mut trace)
        .await?;

    // 如果需要确认，返回需要确认的状态
    if match_result.requires_confirmation {
        return Ok(SkillResult::requires_confirmation(
            uuid::Uuid::new_v4().to_string(),
            trace.trace_id.clone(),
            match_result.confirmation_prompt.unwrap_or_else(|| "是否继续执行？".to_string()),
        ));
    }

    // 参数校验未通过
    if !match_result.validation_passed {
        return Ok(SkillResult::failed(
            uuid::Uuid::new_v4().to_string(),
            trace.trace_id.clone(),
            SkillError::validation(
                match_result.validation_errors.join("; ")
            ),
        ));
    }

    // 执行
    let call = SkillCall::new(&match_result.skill_id, match_result.arguments.clone())
        .with_trace_id(&trace.trace_id)
        .with_context(CallerContext::new(&input)
            .with_security_level(security_level.unwrap_or(1)));

    skill_state.executor.execute(call, &mut trace).await
}

/// 获取 Skill 列表响应
#[derive(Debug, Serialize)]
pub struct ListSkillsResponse {
    /// Skills 列表
    pub skills: Vec<SkillBrief>,
    /// 总数
    pub total: usize,
}

/// 获取所有可用的 Skills 列表
#[tauri::command]
pub async fn list_skills(
    source_filter: Option<String>,
    tag_filter: Option<String>,
    skill_state: State<'_, SkillState>,
) -> AppResult<ListSkillsResponse> {
    let registry: tokio::sync::RwLockReadGuard<'_, SkillRegistry> = skill_state.registry.read().await;

    let skills: Vec<SkillBrief> = if let Some(source) = source_filter {
        registry.list_by_source(&source)
            .into_iter()
            .map(SkillBrief::from)
            .collect()
    } else if let Some(tag) = tag_filter {
        registry.list_by_tag(&tag)
            .into_iter()
            .map(SkillBrief::from)
            .collect()
    } else {
        registry.to_brief_list()
    };

    let total = skills.len();
    Ok(ListSkillsResponse { skills, total })
}

/// Skill 详情响应
#[derive(Debug, Serialize)]
pub struct SkillDetailResponse {
    pub skill: Option<Skill>,
    pub found: bool,
}

/// 获取 Skill 详情
#[tauri::command]
pub async fn get_skill_detail(
    skill_id: String,
    version: Option<String>,
    skill_state: State<'_, SkillState>,
) -> AppResult<SkillDetailResponse> {
    let registry: tokio::sync::RwLockReadGuard<'_, SkillRegistry> = skill_state.registry.read().await;
    
    let skill = registry.get(&skill_id, version.as_deref()).cloned();
    let found = skill.is_some();

    Ok(SkillDetailResponse { skill, found })
}

/// 启用/禁用 Skill
#[tauri::command]
pub async fn set_skill_enabled(
    skill_id: String,
    enabled: bool,
    skill_state: State<'_, SkillState>,
) -> AppResult<bool> {
    let mut registry: tokio::sync::RwLockWriteGuard<'_, SkillRegistry> = skill_state.registry.write().await;
    registry.set_enabled(&skill_id, enabled)?;
    Ok(true)
}

/// 生成 LLM Prompt
#[tauri::command]
pub async fn generate_skill_prompt(
    format: Option<String>,
    skill_ids: Option<Vec<String>>,
    skill_state: State<'_, SkillState>,
) -> AppResult<String> {
    let registry: tokio::sync::RwLockReadGuard<'_, SkillRegistry> = skill_state.registry.read().await;

    let prompt = match format.as_deref() {
        Some("brief") => registry.to_llm_prompt(PromptFormat::Brief),
        Some("detailed") => {
            if let Some(ids) = skill_ids {
                registry.to_detailed_prompt(&ids)
            } else {
                registry.to_llm_prompt(PromptFormat::Detailed)
            }
        }
        Some("openai") => registry.to_llm_prompt(PromptFormat::OpenAIFunctions),
        _ => registry.to_llm_prompt(PromptFormat::Brief),
    };

    Ok(prompt)
}

/// 统计信息响应
#[derive(Debug, Serialize)]
pub struct SkillStatsResponse {
    pub total_skills: usize,
    pub builtin_count: usize,
    pub mcp_count: usize,
    pub plugin_count: usize,
    pub enabled_count: usize,
    pub by_risk_level: std::collections::HashMap<String, usize>,
}

/// 获取 Skill 统计信息
#[tauri::command]
pub async fn get_skill_stats(
    skill_state: State<'_, SkillState>,
) -> AppResult<SkillStatsResponse> {
    let registry: tokio::sync::RwLockReadGuard<'_, SkillRegistry> = skill_state.registry.read().await;

    let all_skills = registry.list_all();
    let enabled_skills = registry.list_enabled();

    let builtin_count = registry.list_by_source("builtin").len();
    let mcp_count = registry.list_by_source("mcp").len();
    let plugin_count = registry.list_by_source("plugin").len();

    let mut by_risk_level = std::collections::HashMap::new();
    for skill in &enabled_skills {
        let level = format!("{:?}", skill.risk_level);
        *by_risk_level.entry(level).or_insert(0) += 1;
    }

    Ok(SkillStatsResponse {
        total_skills: all_skills.len(),
        builtin_count,
        mcp_count,
        plugin_count,
        enabled_count: enabled_skills.len(),
        by_risk_level,
    })
}

// ============================================================================
// 测试
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_skill_state_creation() {
        let state = SkillState::new();
        // 验证注册表已初始化
        let registry = state.registry.read().await;
        assert!(!registry.is_empty());
    }

    #[tokio::test]
    async fn test_recognize_request() {
        let state = SkillState::new();
        let registry = state.registry.read().await;
        
        // 确保有内置 Skills
        assert!(registry.get("builtin.help", None).is_some());
        assert!(registry.get("builtin.search", None).is_some());
    }
}


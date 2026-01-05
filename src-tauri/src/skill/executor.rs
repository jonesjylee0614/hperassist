//! Skill 执行器
//!
//! 负责执行 SkillCall 并返回 SkillResult
//!
//! Phase 1 重构：集成 SkillHandler trait 系统
//! P2-2 重构：集成 EffectsManager 和 TaskService

use std::sync::Arc;
use std::time::Instant;
use tokio::sync::RwLock;
use std::collections::HashMap;

use super::registry::SkillRegistry;
use super::validator::ArgumentValidator;
use super::trace::{TraceContext, DefaultRedactionStrategy, RedactionStrategy};
use super::types::*;
use super::handler::{BoxedHandler, ExecutionContext as HandlerContext};
use super::handlers::register_builtin_handlers;
use crate::db::Database;
use crate::error::{AppError, AppResult};
use crate::policy::engine::{PolicyEngine, PolicyDecision};
use crate::policy::actions::PolicyAction;
use crate::security::SecurityLevel;
use crate::effects::{Effect, EffectOperation, EffectsManager};
use crate::services::TaskService;
use crate::intent::ExecutionResult;

/// Skill 执行函数类型（旧版，保持向后兼容）
pub type SkillHandlerFn = Box<dyn Fn(&SkillCall) -> AppResult<serde_json::Value> + Send + Sync>;

/// 异步 Skill 执行函数类型（旧版，保持向后兼容）
pub type AsyncSkillHandlerFn = Box<
    dyn Fn(SkillCall) -> std::pin::Pin<Box<dyn std::future::Future<Output = AppResult<serde_json::Value>> + Send>>
        + Send
        + Sync,
>;

/// Skill 执行器
pub struct SkillExecutor {
    /// Skill 注册表
    skill_registry: Arc<RwLock<SkillRegistry>>,

    /// 参数校验器
    argument_validator: ArgumentValidator,

    /// 策略引擎
    policy_engine: PolicyEngine,

    /// 脱敏策略
    redaction_strategy: Box<dyn RedactionStrategy>,

    /// 同步执行处理器（旧版）
    handlers: HashMap<String, SkillHandlerFn>,

    /// 异步执行处理器（旧版）
    async_handlers: HashMap<String, AsyncSkillHandlerFn>,

    /// Phase 1: 新的 SkillHandler trait 处理器
    skill_handlers: HashMap<String, BoxedHandler>,

    /// 幂等键缓存（用于防止重复执行）
    idempotency_cache: Arc<RwLock<HashMap<String, SkillResult>>>,

    /// P2-2: EffectsManager 集成
    effects_manager: Option<Arc<EffectsManager>>,

    /// P2-2: TaskService 集成
    task_service: Option<Arc<TaskService>>,

    /// 数据库连接
    database: Option<Arc<Database>>,
}

impl SkillExecutor {
    /// 创建新的执行器
    pub fn new(skill_registry: Arc<RwLock<SkillRegistry>>) -> Self {
        // 注册内置 handlers
        let builtin_handlers = register_builtin_handlers();
        let mut skill_handlers = HashMap::new();
        for handler in builtin_handlers {
            skill_handlers.insert(handler.skill_id().to_string(), handler);
        }

        Self {
            skill_registry,
            argument_validator: ArgumentValidator::new(),
            policy_engine: PolicyEngine::new(),
            redaction_strategy: Box::new(DefaultRedactionStrategy::new()),
            handlers: HashMap::new(),
            async_handlers: HashMap::new(),
            skill_handlers,
            idempotency_cache: Arc::new(RwLock::new(HashMap::new())),
            effects_manager: None,
            task_service: None,
            database: None,
        }
    }

    /// P2-2: 设置 EffectsManager
    pub fn with_effects_manager(mut self, effects_manager: Arc<EffectsManager>) -> Self {
        self.effects_manager = Some(effects_manager);
        self
    }

    /// P2-2: 设置 TaskService
    pub fn with_task_service(mut self, task_service: Arc<TaskService>) -> Self {
        self.task_service = Some(task_service);
        self
    }

    /// 设置数据库连接
    pub fn with_database(mut self, database: Arc<Database>) -> Self {
        self.database = Some(database);
        self
    }

    /// 注册同步处理器（旧版 API）
    pub fn register_handler(&mut self, skill_id: impl Into<String>, handler: SkillHandlerFn) {
        self.handlers.insert(skill_id.into(), handler);
    }

    /// 注册异步处理器（旧版 API）
    pub fn register_async_handler(&mut self, skill_id: impl Into<String>, handler: AsyncSkillHandlerFn) {
        self.async_handlers.insert(skill_id.into(), handler);
    }

    /// Phase 1: 注册新的 SkillHandler
    pub fn register_skill_handler(&mut self, handler: BoxedHandler) {
        self.skill_handlers.insert(handler.skill_id().to_string(), handler);
    }

    /// 执行 SkillCall
    pub async fn execute(&self, call: SkillCall, trace: &mut TraceContext) -> AppResult<SkillResult> {
        let start_time = Instant::now();

        trace.log("execution_started", serde_json::json!({
            "call_id": &call.call_id,
            "skill_id": &call.skill_id,
            "dry_run": call.dry_run
        }));

        // 检查幂等键
        if let Some(key) = &call.idempotency_key {
            let cache = self.idempotency_cache.read().await;
            if let Some(cached_result) = cache.get(key) {
                trace.log("idempotency_hit", serde_json::json!({
                    "key": key
                }));
                return Ok(cached_result.clone());
            }
        }

        // 获取 Skill 定义
        let registry = self.skill_registry.read().await;
        let skill = registry.get(&call.skill_id, call.skill_version.as_deref())
            .ok_or_else(|| AppError::NotFound(format!("Skill {} 不存在", call.skill_id)))?
            .clone();
        drop(registry);

        // 校验参数
        let validation_errors = self.argument_validator.validate(&skill.args_schema, &call.arguments);
        if !validation_errors.is_empty() {
            trace.log("validation_failed", serde_json::json!({
                "errors": validation_errors.iter().map(|e| e.to_string()).collect::<Vec<_>>()
            }));
            return Ok(SkillResult::failed(
                call.call_id.clone(),
                call.trace_id.clone(),
                SkillError::validation(
                    validation_errors.iter().map(|e| e.to_string()).collect::<Vec<_>>().join("; ")
                ),
            ));
        }

        // 策略检查
        let security_level = security_level_from_u8(call.caller_context.security_level);
        let policy_decision = self.policy_engine.check(
            PolicyAction::ToolCall,
            security_level,
            Some(&format!("{:?}", skill.risk_level)),
        );

        match policy_decision {
            PolicyDecision::Deny => {
                trace.log("policy_denied", serde_json::json!({
                    "reason": "policy_check_failed"
                }));
                return Ok(SkillResult::failed(
                    call.call_id.clone(),
                    call.trace_id.clone(),
                    SkillError::permission_denied("策略检查未通过"),
                ));
            }
            PolicyDecision::Confirm => {
                trace.log("confirmation_required", serde_json::json!({}));
                return Ok(SkillResult::requires_confirmation(
                    call.call_id.clone(),
                    call.trace_id.clone(),
                    format!("执行 {} 需要确认", skill.name),
                ));
            }
            _ => {}
        }

        // 如果是预演模式，不真正执行
        if call.dry_run {
            trace.log("dry_run_completed", serde_json::json!({
                "would_execute": &call.skill_id
            }));
            return Ok(SkillResult::success(
                call.call_id.clone(),
                call.trace_id.clone(),
                serde_json::json!({
                    "dry_run": true,
                    "would_execute": call.skill_id,
                    "arguments": self.redaction_strategy.redact(&call.arguments, &call.skill_id)
                }),
            ).with_duration(start_time.elapsed().as_millis() as u64));
        }

        // 执行 Skill
        let result = self.execute_skill_internal(&call, &skill, trace).await;

        // 计算执行时间
        let duration_ms = start_time.elapsed().as_millis() as u64;

        // 构建结果
        let mut skill_result = match result {
            Ok(data) => {
                let mut result = SkillResult::success(
                    call.call_id.clone(),
                    call.trace_id.clone(),
                    data,
                );
                result.duration_ms = duration_ms;
                result
            }
            Err(e) => {
                let mut result = SkillResult::failed(
                    call.call_id.clone(),
                    call.trace_id.clone(),
                    SkillError::internal(e.to_string()),
                );
                result.duration_ms = duration_ms;
                result
            }
        };

        // 添加审计事件
        skill_result.audit_events.push(AuditEvent::skill_called(
            &call.skill_id,
            self.redaction_strategy.redact(&call.arguments, &call.skill_id),
        ));
        skill_result.audit_events.push(AuditEvent::execution_completed(
            &skill_result.status,
            duration_ms,
        ));

        trace.log("execution_completed", serde_json::json!({
            "status": &skill_result.status,
            "duration_ms": duration_ms
        }));

        // 缓存幂等结果
        if let Some(key) = &call.idempotency_key {
            if skill_result.status.is_success() {
                let mut cache = self.idempotency_cache.write().await;
                cache.insert(key.clone(), skill_result.clone());
            }
        }

        Ok(skill_result)
    }

    /// 内部执行逻辑
    async fn execute_skill_internal(
        &self,
        call: &SkillCall,
        skill: &Skill,
        trace: &mut TraceContext,
    ) -> AppResult<serde_json::Value> {
        // Phase 1: 优先使用新的 SkillHandler trait 系统
        if let Some(handler) = self.skill_handlers.get(&call.skill_id) {
            trace.log("using_skill_handler", serde_json::json!({
                "skill_id": &call.skill_id
            }));
            
            // 构建执行上下文
            if let (Some(db), Some(em)) = (&self.database, &self.effects_manager) {
                let ctx = HandlerContext::new(
                    &call.trace_id,
                    call.caller_context.session_id.as_deref().unwrap_or("system"),
                    db.clone(),
                    em.clone(),
                ).with_dry_run(call.dry_run);
                
                let result = handler.execute(&ctx, &call.arguments).await?;
                
                // 将 ExecutionResult 转换为 serde_json::Value
                return Ok(serde_json::json!({
                    "success": result.success,
                    "message": result.message,
                    "data": result.data,
                    "suggestions": result.suggestions,
                }));
            } else {
                trace.log("skill_handler_fallback", serde_json::json!({
                    "reason": "missing_database_or_effects_manager"
                }));
                // 如果没有数据库或 EffectsManager，回退到旧的执行方式
            }
        }

        // 检查是否有异步处理器（旧版）
        if let Some(handler) = self.async_handlers.get(&call.skill_id) {
            trace.log("using_async_handler", serde_json::json!({}));
            return handler(call.clone()).await;
        }

        // 检查是否有同步处理器（旧版）
        if let Some(handler) = self.handlers.get(&call.skill_id) {
            trace.log("using_sync_handler", serde_json::json!({}));
            return handler(call);
        }

        // 使用内置处理器（后备）
        self.execute_builtin_skill(call, skill, trace).await
    }

    /// 执行内置 Skill
    async fn execute_builtin_skill(
        &self,
        call: &SkillCall,
        skill: &Skill,
        trace: &mut TraceContext,
    ) -> AppResult<serde_json::Value> {
        match call.skill_id.as_str() {
            "builtin.conversation" => {
                let message = call.arguments.get("message")
                    .and_then(|m| m.as_str())
                    .unwrap_or("");
                Ok(serde_json::json!({
                    "type": "conversation",
                    "message": message,
                    "response": format!("收到你的消息: {}", message)
                }))
            }
            "builtin.help" => {
                Ok(serde_json::json!({
                    "type": "help",
                    "content": self.generate_help_content()
                }))
            }
            "builtin.search" => {
                let query = call.arguments.get("query")
                    .and_then(|q| q.as_str())
                    .unwrap_or("");
                trace.log("search_query", serde_json::json!({"query": query}));
                // 实际搜索逻辑应该调用 search 模块
                Ok(serde_json::json!({
                    "type": "search",
                    "query": query,
                    "results": [],
                    "message": format!("搜索: {}", query)
                }))
            }
            "builtin.list_tasks" => {
                let status = call.arguments.get("status").and_then(|s| s.as_str());
                // 实际应该调用任务仓库
                Ok(serde_json::json!({
                    "type": "task_list",
                    "filter": {"status": status},
                    "tasks": [],
                    "message": "获取任务列表"
                }))
            }
            "builtin.list_entries" => {
                let entry_type = call.arguments.get("entry_type").and_then(|t| t.as_str());
                Ok(serde_json::json!({
                    "type": "entry_list",
                    "filter": {"entry_type": entry_type},
                    "entries": [],
                    "message": "获取记录列表"
                }))
            }
            // P2-2: 写操作走 EffectsManager
            "builtin.create_entry" => {
                let content = call.arguments.get("content")
                    .and_then(|c| c.as_str())
                    .unwrap_or("");
                let entry_type = call.arguments.get("entry_type")
                    .and_then(|t| t.as_str())
                    .unwrap_or("note");
                
                // 使用 EffectsManager
                if let Some(em) = &self.effects_manager {
                    let trace_id = call.trace_id.clone();
                    let plan_id = uuid::Uuid::new_v4().to_string();
                    let session_id = &call.caller_context.original_input;
                    
                    let data = serde_json::json!({
                        "content": content,
                        "entry_type": entry_type,
                        "security_level": 1,
                    });
                    
                    let mut effect = Effect::new(
                        &plan_id,
                        &trace_id,
                        session_id,
                        EffectOperation::Create,
                        "entry",
                        data,
                    );
                    
                    match em.apply(&mut effect).await {
                        Ok(result) => Ok(serde_json::json!({
                            "type": "entry_created",
                            "entry_id": result.created_id,
                            "content": content,
                            "entry_type": entry_type,
                            "message": result.message
                        })),
                        Err(e) => Err(e),
                    }
                } else {
                    // 后备：模拟执行
                    let entry_id = uuid::Uuid::new_v4().to_string();
                    Ok(serde_json::json!({
                        "type": "entry_created",
                        "entry_id": entry_id,
                        "content": content,
                        "entry_type": entry_type,
                        "message": "记录已创建（模拟）"
                    }))
                }
            }
            // P2-2: 写操作走 EffectsManager
            "builtin.create_task" => {
                let title = call.arguments.get("title")
                    .and_then(|t| t.as_str())
                    .unwrap_or("");
                let description = call.arguments.get("description")
                    .and_then(|d| d.as_str());
                let priority = call.arguments.get("priority")
                    .and_then(|p| p.as_i64());
                let due_date = call.arguments.get("due_date")
                    .and_then(|d| d.as_i64())
                    .or_else(|| call.arguments.get("due_time").and_then(|d| d.as_i64()));
                
                // 使用 EffectsManager
                if let Some(em) = &self.effects_manager {
                    let trace_id = call.trace_id.clone();
                    let plan_id = uuid::Uuid::new_v4().to_string();
                    let session_id = &call.caller_context.original_input;
                    
                    let mut data = serde_json::json!({
                        "title": title,
                        "status": "pending",
                    });
                    
                    if let Some(desc) = description {
                        data["description"] = serde_json::json!(desc);
                    }
                    if let Some(p) = priority {
                        data["priority"] = serde_json::json!(p);
                    }
                    if let Some(dd) = due_date {
                        data["due_date"] = serde_json::json!(dd);
                    }
                    
                    let mut effect = Effect::new(
                        &plan_id,
                        &trace_id,
                        session_id,
                        EffectOperation::Create,
                        "task",
                        data,
                    );
                    
                    tracing::info!("SkillExecutor: Applying effect for create_task, title={}", title);
                    match em.apply(&mut effect).await {
                        Ok(result) => {
                            tracing::info!("SkillExecutor: Task created successfully, task_id={:?}", result.created_id);
                            Ok(serde_json::json!({
                                "type": "task_created",
                                "task_id": result.created_id,
                                "title": title,
                                "message": format!("✅ 已创建任务「{}」", title)
                            }))
                        }
                        Err(e) => {
                            tracing::error!("SkillExecutor: Failed to create task: {}", e);
                            Err(e)
                        }
                    }
                } else {
                    // 后备：模拟执行
                    let task_id = uuid::Uuid::new_v4().to_string();
                    Ok(serde_json::json!({
                        "type": "task_created",
                        "task_id": task_id,
                        "title": title,
                        "message": format!("任务已创建（模拟）: {}", title)
                    }))
                }
            }
            // P2-2: 写操作走 EffectsManager
            "builtin.complete_task" => {
                let task_id = call.arguments.get("task_id")
                    .and_then(|t| t.as_str())
                    .unwrap_or("");
                
                if let Some(em) = &self.effects_manager {
                    let trace_id = call.trace_id.clone();
                    let plan_id = uuid::Uuid::new_v4().to_string();
                    let session_id = &call.caller_context.original_input;
                    
                    let mut effect = Effect::new(
                        &plan_id,
                        &trace_id,
                        session_id,
                        EffectOperation::Complete,
                        "task",
                        serde_json::json!({}),
                    );
                    effect.resource_id = Some(task_id.to_string());
                    
                    match em.apply(&mut effect).await {
                        Ok(result) => Ok(serde_json::json!({
                            "type": "task_completed",
                            "task_id": task_id,
                            "message": result.message
                        })),
                        Err(e) => Err(e),
                    }
                } else {
                    Ok(serde_json::json!({
                        "type": "task_completed",
                        "task_id": task_id,
                        "message": "任务已完成（模拟）"
                    }))
                }
            }
            // P2-2: 写操作走 EffectsManager
            "builtin.update_entry" => {
                let entry_id = call.arguments.get("entry_id")
                    .and_then(|e| e.as_str())
                    .unwrap_or("");
                
                if let Some(em) = &self.effects_manager {
                    let trace_id = call.trace_id.clone();
                    let plan_id = uuid::Uuid::new_v4().to_string();
                    let session_id = &call.caller_context.original_input;
                    
                    let mut effect = Effect::new(
                        &plan_id,
                        &trace_id,
                        session_id,
                        EffectOperation::Update,
                        "entry",
                        call.arguments.clone(),
                    );
                    effect.resource_id = Some(entry_id.to_string());
                    
                    match em.apply(&mut effect).await {
                        Ok(result) => Ok(serde_json::json!({
                            "type": "entry_updated",
                            "entry_id": entry_id,
                            "message": result.message
                        })),
                        Err(e) => Err(e),
                    }
                } else {
                    Ok(serde_json::json!({
                        "type": "entry_updated",
                        "entry_id": entry_id,
                        "message": "记录已更新（模拟）"
                    }))
                }
            }
            // P2-2: 写操作走 EffectsManager
            "builtin.delete_entry" => {
                let entry_id = call.arguments.get("entry_id")
                    .and_then(|e| e.as_str())
                    .unwrap_or("");
                
                if let Some(em) = &self.effects_manager {
                    let trace_id = call.trace_id.clone();
                    let plan_id = uuid::Uuid::new_v4().to_string();
                    let session_id = &call.caller_context.original_input;
                    
                    let mut effect = Effect::new(
                        &plan_id,
                        &trace_id,
                        session_id,
                        EffectOperation::Delete,
                        "entry",
                        serde_json::json!({}),
                    );
                    effect.resource_id = Some(entry_id.to_string());
                    
                    match em.apply(&mut effect).await {
                        Ok(result) => Ok(serde_json::json!({
                            "type": "entry_deleted",
                            "entry_id": entry_id,
                            "message": result.message
                        })),
                        Err(e) => Err(e),
                    }
                } else {
                    Ok(serde_json::json!({
                        "type": "entry_deleted",
                        "entry_id": entry_id,
                        "message": "记录已删除（模拟）"
                    }))
                }
            }
            "builtin.get_insights" => {
                let time_range = call.arguments.get("time_range")
                    .and_then(|t| t.as_str())
                    .unwrap_or("week");
                
                Ok(serde_json::json!({
                    "type": "insights",
                    "time_range": time_range,
                    "insights": [],
                    "message": "生成洞察中..."
                }))
            }
            "builtin.settings" => {
                let action = call.arguments.get("action")
                    .and_then(|a| a.as_str())
                    .unwrap_or("open");
                
                Ok(serde_json::json!({
                    "type": "settings",
                    "action": action,
                    "message": "打开设置"
                }))
            }
            _ => {
                // MCP 或插件 Skill
                match &skill.source {
                    SkillSource::MCP { server_id, .. } => {
                        // 调用 MCP 执行
                        trace.log("mcp_execution", serde_json::json!({
                            "server_id": server_id
                        }));
                        Err(AppError::Internal(format!("MCP Skill 执行未实现: {}", call.skill_id)))
                    }
                    SkillSource::Plugin { plugin_id, .. } => {
                        trace.log("plugin_execution", serde_json::json!({
                            "plugin_id": plugin_id
                        }));
                        Err(AppError::Internal(format!("Plugin Skill 执行未实现: {}", call.skill_id)))
                    }
                    _ => {
                        Err(AppError::NotFound(format!("未知的 Skill: {}", call.skill_id)))
                    }
                }
            }
        }
    }

    /// 生成帮助内容
    fn generate_help_content(&self) -> String {
        r#"HyperAssist AI 命令帮助

快捷操作:
• 直接输入文字 → 记录想法
• ?关键词 → 快速搜索
• /task 内容 → 创建任务
• /search 关键词 → 搜索
• /settings → 打开设置

示例:
• "记录：今天学了 Rust"
• "?会议记录"
• "创建任务 完成项目文档"
• "总结一下本周"

按 ESC 关闭此窗口"#.to_string()
    }

    /// 从 SkillMatch 创建 SkillCall
    pub fn create_call_from_match(&self, skill_match: &SkillMatch, original_input: &str) -> SkillCall {
        SkillCall::new(&skill_match.skill_id, skill_match.arguments.clone())
            .with_trace_id(&skill_match.trace_id)
            .with_context(CallerContext::new(original_input))
    }
}

/// SecurityLevel 转换辅助函数
fn security_level_from_u8(value: u8) -> SecurityLevel {
    SecurityLevel::from_u8(value).unwrap_or(SecurityLevel::Personal)
}

// ============================================================================
// 测试
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skill::registry::create_shared_registry;

    #[tokio::test]
    async fn test_execute_help() {
        let registry = create_shared_registry();
        let executor = SkillExecutor::new(registry);
        let mut trace = TraceContext::new();

        let call = SkillCall::new("builtin.help", serde_json::json!({}));
        let result = executor.execute(call, &mut trace).await.unwrap();

        assert!(result.status.is_success());
        assert!(result.data.is_some());
    }

    #[tokio::test]
    async fn test_execute_conversation() {
        let registry = create_shared_registry();
        let executor = SkillExecutor::new(registry);
        let mut trace = TraceContext::new();

        let call = SkillCall::new("builtin.conversation", serde_json::json!({
            "message": "你好"
        }));
        let result = executor.execute(call, &mut trace).await.unwrap();

        assert!(result.status.is_success());
    }

    #[tokio::test]
    async fn test_execute_search() {
        let registry = create_shared_registry();
        let executor = SkillExecutor::new(registry);
        let mut trace = TraceContext::new();

        let call = SkillCall::new("builtin.search", serde_json::json!({
            "query": "测试搜索"
        }));
        let result = executor.execute(call, &mut trace).await.unwrap();

        assert!(result.status.is_success());
    }

    #[tokio::test]
    async fn test_validation_error() {
        let registry = create_shared_registry();
        let executor = SkillExecutor::new(registry);
        let mut trace = TraceContext::new();

        // search 需要 query 参数
        let call = SkillCall::new("builtin.search", serde_json::json!({}));
        let result = executor.execute(call, &mut trace).await.unwrap();

        assert!(!result.status.is_success());
        assert!(result.error.is_some());
    }

    #[tokio::test]
    async fn test_dry_run() {
        let registry = create_shared_registry();
        let executor = SkillExecutor::new(registry);
        let mut trace = TraceContext::new();

        let call = SkillCall::new("builtin.create_entry", serde_json::json!({
            "content": "测试内容"
        }))
        .with_dry_run(true);

        let result = executor.execute(call, &mut trace).await.unwrap();

        assert!(result.status.is_success());
        assert!(result.data.as_ref().unwrap().get("dry_run").is_some());
    }

    #[tokio::test]
    async fn test_idempotency() {
        let registry = create_shared_registry();
        let executor = SkillExecutor::new(registry);
        let mut trace = TraceContext::new();

        let call = SkillCall::new("builtin.help", serde_json::json!({}))
            .with_idempotency_key("test-key-123");

        // 第一次执行
        let result1 = executor.execute(call.clone(), &mut trace).await.unwrap();
        assert!(result1.status.is_success());

        // 第二次执行应该返回缓存结果
        let result2 = executor.execute(call, &mut trace).await.unwrap();
        assert_eq!(result1.call_id, result2.call_id);
    }
}


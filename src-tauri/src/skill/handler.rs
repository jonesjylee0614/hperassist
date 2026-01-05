//! Skill Handler 模块
//!
//! 定义 SkillHandler trait 和 ExecutionContext，
//! 实现去中心化的 Skill 执行逻辑。

use std::sync::Arc;
use std::future::Future;
use std::pin::Pin;

use crate::db::Database;
use crate::effects::EffectsManager;
use crate::error::AppResult;
use crate::intent::ExecutionResult;

// ============================================================================
// ExecutionContext - 执行上下文
// ============================================================================

/// 执行上下文
/// 
/// 包含执行 Skill 所需的所有依赖和上下文信息
#[derive(Clone)]
pub struct ExecutionContext {
    /// 追踪 ID
    pub trace_id: String,
    /// 会话 ID
    pub session_id: String,
    /// 数据库连接
    pub db: Arc<Database>,
    /// Effects 管理器
    pub effects_manager: Arc<EffectsManager>,
    /// 是否为 dry-run 模式
    pub dry_run: bool,
    /// 确认令牌（用于高风险操作）
    pub confirmation_token: Option<String>,
}

impl ExecutionContext {
    /// 创建新的执行上下文
    pub fn new(
        trace_id: impl Into<String>,
        session_id: impl Into<String>,
        db: Arc<Database>,
        effects_manager: Arc<EffectsManager>,
    ) -> Self {
        Self {
            trace_id: trace_id.into(),
            session_id: session_id.into(),
            db,
            effects_manager,
            dry_run: false,
            confirmation_token: None,
        }
    }

    /// 设置 dry-run 模式
    pub fn with_dry_run(mut self, dry_run: bool) -> Self {
        self.dry_run = dry_run;
        self
    }

    /// 设置确认令牌
    pub fn with_confirmation_token(mut self, token: impl Into<String>) -> Self {
        self.confirmation_token = Some(token.into());
        self
    }
}

// ============================================================================
// SkillHandler Trait
// ============================================================================

/// 异步执行函数返回类型
pub type ExecuteFuture<'a> = Pin<Box<dyn Future<Output = AppResult<ExecutionResult>> + Send + 'a>>;

/// Skill 处理器 Trait
/// 
/// 每个 Skill 实现此 trait 来定义自己的执行逻辑
/// 
/// 注意：使用手动的 Future 返回类型而非 async_trait 以保证 dyn 兼容性
pub trait SkillHandler: Send + Sync {
    /// 返回处理的 Skill ID
    fn skill_id(&self) -> &str;

    /// 执行 Skill
    /// 
    /// # Arguments
    /// * `ctx` - 执行上下文
    /// * `arguments` - Skill 参数（已经过校验）
    /// 
    /// # Returns
    /// ExecutionResult 包含执行结果
    fn execute<'a>(
        &'a self,
        ctx: &'a ExecutionContext,
        arguments: &'a serde_json::Value,
    ) -> ExecuteFuture<'a>;

    /// 是否支持 dry-run 模式（默认支持）
    fn supports_dry_run(&self) -> bool {
        true
    }

    /// 是否需要确认（默认不需要）
    fn requires_confirmation(&self) -> bool {
        false
    }
}

// ============================================================================
// BoxedHandler - 动态分发
// ============================================================================

/// 动态分发的 Handler 类型
pub type BoxedHandler = Box<dyn SkillHandler>;

/// 异步 Handler 函数类型（用于简单场景）
pub type AsyncHandlerFn = Box<
    dyn Fn(ExecutionContext, serde_json::Value) 
        -> Pin<Box<dyn Future<Output = AppResult<ExecutionResult>> + Send>>
        + Send 
        + Sync,
>;

/// 从闘包创建 Handler
pub fn handler_from_fn<F, Fut>(
    skill_id: impl Into<String>,
    f: F,
) -> impl SkillHandler
where
    F: Fn(ExecutionContext, serde_json::Value) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = AppResult<ExecutionResult>> + Send + 'static,
{
    FnHandler {
        skill_id: skill_id.into(),
        handler: Box::new(move |ctx, args| Box::pin(f(ctx, args))),
    }
}

struct FnHandler {
    skill_id: String,
    handler: AsyncHandlerFn,
}

impl SkillHandler for FnHandler {
    fn skill_id(&self) -> &str {
        &self.skill_id
    }

    fn execute<'a>(
        &'a self,
        ctx: &'a ExecutionContext,
        arguments: &'a serde_json::Value,
    ) -> ExecuteFuture<'a> {
        let ctx_clone = ctx.clone();
        let args_clone = arguments.clone();
        Box::pin(async move {
            (self.handler)(ctx_clone, args_clone).await
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_execution_context_builder() {
        // 这个测试需要实际的 Database 和 EffectsManager
        // 在集成测试中实现
    }
}


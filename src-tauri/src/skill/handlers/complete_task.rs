//! 完成任务 Handler

use async_trait::async_trait;
use crate::effects::{Effect, EffectOperation};
use crate::error::AppResult;
use crate::intent::ExecutionResult;
use crate::skill::handler::{ExecutionContext, SkillHandler};

/// 完成任务 Handler
pub struct CompleteTaskHandler;

#[async_trait]
impl SkillHandler for CompleteTaskHandler {
    fn skill_id(&self) -> &str {
        "builtin.complete_task"
    }

    async fn execute(
        &self,
        ctx: &ExecutionContext,
        arguments: &serde_json::Value,
    ) -> AppResult<ExecutionResult> {
        // 解析参数
        let task_id = arguments.get("task_id")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        
        if task_id.is_empty() {
            return Ok(ExecutionResult {
                success: false,
                message: "请指定要完成的任务".to_string(),
                data: None,
                suggestions: vec!["查看我的任务".to_string()],
            });
        }
        
        // 创建 Effect
        let plan_id = uuid::Uuid::new_v4().to_string();
        let mut effect = Effect::new(
            &plan_id,
            &ctx.trace_id,
            &ctx.session_id,
            EffectOperation::Complete,
            "task",
            serde_json::json!({}),
        );
        effect.resource_id = Some(task_id.to_string());
        
        // 应用 Effect
        match ctx.effects_manager.apply(&mut effect).await {
            Ok(_result) => Ok(ExecutionResult {
                success: true,
                message: "✅ 任务已完成！".to_string(),
                data: Some(serde_json::json!({
                    "type": "task_completed",
                    "task_id": task_id,
                })),
                suggestions: vec!["查看其他任务".to_string(), "创建新任务".to_string()],
            }),
            Err(e) => Ok(ExecutionResult {
                success: false,
                message: format!("完成任务失败: {}", e),
                data: None,
                suggestions: vec!["重试".to_string()],
            }),
        }
    }
}


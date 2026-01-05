//! 创建任务 Handler

use crate::effects::{Effect, EffectOperation};
use crate::intent::ExecutionResult;
use crate::skill::handler::{ExecutionContext, ExecuteFuture, SkillHandler};

/// 创建任务 Handler
pub struct CreateTaskHandler;

impl SkillHandler for CreateTaskHandler {
    fn skill_id(&self) -> &str {
        "builtin.create_task"
    }

    fn requires_confirmation(&self) -> bool {
        false // 创建任务不需要确认
    }

    fn execute<'a>(
        &'a self,
        ctx: &'a ExecutionContext,
        arguments: &'a serde_json::Value,
    ) -> ExecuteFuture<'a> {
        Box::pin(async move {
            // 解析参数
            let title = arguments.get("title")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            
            if title.is_empty() {
                return Ok(ExecutionResult {
                    success: false,
                    message: "请提供任务标题".to_string(),
                    data: None,
                    suggestions: vec!["创建任务 [任务内容]".to_string()],
                });
            }
            
            let description = arguments.get("description")
                .and_then(|v| v.as_str());
            let priority = arguments.get("priority")
                .and_then(|v| v.as_i64())
                .map(|p| p as i32);
            let due_date = arguments.get("due_date")
                .and_then(|v| v.as_i64())
                .or_else(|| arguments.get("due_time").and_then(|v| v.as_i64()));
            
            // 构建 Effect 数据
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
            
            // 创建 Effect
            let plan_id = uuid::Uuid::new_v4().to_string();
            let mut effect = Effect::new(
                &plan_id,
                &ctx.trace_id,
                &ctx.session_id,
                EffectOperation::Create,
                "task",
                data,
            );
            
            // 应用 Effect
            match ctx.effects_manager.apply(&mut effect).await {
                Ok(result) => Ok(ExecutionResult {
                    success: true,
                    message: format!("✅ 已创建任务「{}」", title),
                    data: Some(serde_json::json!({
                        "type": "task_created",
                        "task_id": result.created_id,
                        "title": title,
                    })),
                    suggestions: vec!["查看我的任务".to_string(), "创建另一个任务".to_string()],
                }),
                Err(e) => Ok(ExecutionResult {
                    success: false,
                    message: format!("创建任务失败: {}", e),
                    data: None,
                    suggestions: vec!["重试".to_string()],
                }),
            }
        })
    }
}

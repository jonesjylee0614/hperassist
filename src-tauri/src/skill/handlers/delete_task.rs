//! 删除任务 Handler

use crate::effects::{Effect, EffectOperation};
use crate::intent::ExecutionResult;
use crate::skill::handler::{ExecutionContext, ExecuteFuture, SkillHandler};

/// 删除任务 Handler
pub struct DeleteTaskHandler;

impl SkillHandler for DeleteTaskHandler {
    fn skill_id(&self) -> &str {
        "builtin.delete_task"
    }

    fn execute<'a>(
        &'a self,
        ctx: &'a ExecutionContext,
        arguments: &'a serde_json::Value,
    ) -> ExecuteFuture<'a> {
        Box::pin(async move {
            // 解析参数 - 支持 task_index 或 task_id
            let task_index = arguments.get("task_index")
                .and_then(|v| v.as_i64())
                .map(|v| v as usize);
            
            let task_id = arguments.get("task_id")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());

            // 如果有 task_index，需要从会话上下文中获取实际的 task_id
            let actual_task_id = if let Some(index) = task_index {
                // 需要从会话的列表上下文中获取对应的任务 ID
                // 这里暂时返回需要确认的消息
                return Ok(ExecutionResult {
                    success: false,
                    message: format!("确认要删除第 {} 个任务吗？请输入任务ID或确认。", index),
                    data: Some(serde_json::json!({
                        "type": "confirm_delete",
                        "task_index": index,
                        "need_confirmation": true,
                    })),
                    suggestions: vec![
                        "是的，删除它".to_string(),
                        "取消".to_string(),
                        "查看任务详情".to_string(),
                    ],
                });
            } else if let Some(id) = task_id {
                id
            } else {
                return Ok(ExecutionResult {
                    success: false,
                    message: "请指定要删除的任务（编号或ID）".to_string(),
                    data: None,
                    suggestions: vec!["查看我的任务".to_string()],
                });
            };
            
            // 创建删除 Effect
            let plan_id = uuid::Uuid::new_v4().to_string();
            let mut effect = Effect::new(
                &plan_id,
                &ctx.trace_id,
                &ctx.session_id,
                EffectOperation::Delete,
                "task",
                serde_json::json!({}),
            );
            effect.resource_id = Some(actual_task_id.clone());
            
            // 应用 Effect
            match ctx.effects_manager.apply(&mut effect).await {
                Ok(_result) => Ok(ExecutionResult {
                    success: true,
                    message: "🗑️ 任务已删除！".to_string(),
                    data: Some(serde_json::json!({
                        "type": "task_deleted",
                        "task_id": actual_task_id,
                    })),
                    suggestions: vec!["查看我的任务".to_string(), "创建新任务".to_string()],
                }),
                Err(e) => Ok(ExecutionResult {
                    success: false,
                    message: format!("删除任务失败: {}", e),
                    data: None,
                    suggestions: vec!["重试".to_string()],
                }),
            }
        })
    }
}


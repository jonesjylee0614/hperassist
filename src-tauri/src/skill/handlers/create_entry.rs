//! 创建记录 Handler

use crate::effects::{Effect, EffectOperation};
use crate::intent::ExecutionResult;
use crate::skill::handler::{ExecutionContext, ExecuteFuture, SkillHandler};

/// 创建记录 Handler
pub struct CreateEntryHandler;

impl SkillHandler for CreateEntryHandler {
    fn skill_id(&self) -> &str {
        "builtin.create_entry"
    }

    fn execute<'a>(
        &'a self,
        ctx: &'a ExecutionContext,
        arguments: &'a serde_json::Value,
    ) -> ExecuteFuture<'a> {
        Box::pin(async move {
            // 解析参数
            let content = arguments.get("content")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            
            if content.is_empty() {
                return Ok(ExecutionResult {
                    success: false,
                    message: "请提供记录内容".to_string(),
                    data: None,
                    suggestions: vec!["记录 [内容]".to_string()],
                });
            }
            
            let entry_type = arguments.get("entry_type")
                .and_then(|v| v.as_str())
                .unwrap_or("note");
            let security_level = arguments.get("security_level")
                .and_then(|v| v.as_i64())
                .unwrap_or(1);
            
            // 构建 Effect 数据
            let data = serde_json::json!({
                "content": content,
                "entry_type": entry_type,
                "security_level": security_level,
            });
            
            // 创建 Effect
            let plan_id = uuid::Uuid::new_v4().to_string();
            let mut effect = Effect::new(
                &plan_id,
                &ctx.trace_id,
                &ctx.session_id,
                EffectOperation::Create,
                "entry",
                data,
            );
            
            // 应用 Effect
            match ctx.effects_manager.apply(&mut effect).await {
                Ok(result) => {
                    let type_label = match entry_type {
                        "idea" => "想法",
                        "task" => "任务",
                        "diary" => "日记",
                        "knowledge" => "知识",
                        "emotion" => "心情",
                        _ => "记录",
                    };
                    
                    Ok(ExecutionResult {
                        success: true,
                        message: format!("✅ 已记录{}", type_label),
                        data: Some(serde_json::json!({
                            "type": "entry_created",
                            "entry_id": result.created_id,
                            "content": content,
                            "entry_type": entry_type,
                        })),
                        suggestions: vec!["查看我的记录".to_string(), "继续记录".to_string()],
                    })
                }
                Err(e) => Ok(ExecutionResult {
                    success: false,
                    message: format!("记录失败: {}", e),
                    data: None,
                    suggestions: vec!["重试".to_string()],
                }),
            }
        })
    }
}

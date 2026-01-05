//! 查看任务 Handler

use async_trait::async_trait;
use crate::db::models::task::TaskListQuery;
use crate::db::repository::TaskRepository;
use crate::error::AppResult;
use crate::intent::ExecutionResult;
use crate::skill::handler::{ExecutionContext, SkillHandler};

/// 查看任务 Handler
pub struct ListTasksHandler;

#[async_trait]
impl SkillHandler for ListTasksHandler {
    fn skill_id(&self) -> &str {
        "builtin.list_tasks"
    }

    async fn execute(
        &self,
        ctx: &ExecutionContext,
        arguments: &serde_json::Value,
    ) -> AppResult<ExecutionResult> {
        let conn = ctx.db.get_conn()?;
        
        // 解析参数
        let status = arguments.get("status").and_then(|v| v.as_str());
        let limit = arguments.get("limit")
            .and_then(|v| v.as_i64())
            .unwrap_or(50);
        
        let query = TaskListQuery {
            status: status.map(|s| s.to_string()),
            limit: Some(limit),
            offset: Some(0),
            ..Default::default()
        };
        
        let tasks = TaskRepository::list(&conn, &query)?;
        let count = tasks.len();
        let total = count as i64;
        
        // 生成友好消息
        let message = if count == 0 {
            "暂时没有任务。".to_string()
        } else {
            let mut msg = format!("共 {} 个任务：\n\n", total);
            
            for (i, task) in tasks.iter().take(10).enumerate() {
                let title_preview: String = task.title.chars().take(50).collect();
                let ellipsis = if task.title.chars().count() > 50 { "..." } else { "" };
                
                let status_icon = match task.status.as_str() {
                    "completed" => "✅",
                    "in_progress" => "🔄",
                    "cancelled" => "❌",
                    _ => "⬜",
                };
                
                msg.push_str(&format!("{}. {} {}{}\n", i + 1, status_icon, title_preview, ellipsis));
            }
            
            if total > 10 {
                msg.push_str(&format!("\n还有 {} 个任务未显示。", total - 10));
            }
            
            msg
        };
        
        Ok(ExecutionResult {
            success: true,
            message,
            data: Some(serde_json::json!({
                "type": "task_list",
                "count": count,
                "total": total,
                "tasks": tasks.iter().map(|t| serde_json::json!({
                    "id": t.id,
                    "title": t.title,
                    "content": t.title, // 向后兼容
                    "status": t.status,
                    "priority": t.priority,
                    "due_date": t.due_date,
                    "created_at": t.created_at,
                })).collect::<Vec<_>>(),
            })),
            suggestions: if count > 0 {
                vec!["创建新任务".to_string(), "搜索任务".to_string()]
            } else {
                vec!["创建一个任务".to_string()]
            },
        })
    }
}


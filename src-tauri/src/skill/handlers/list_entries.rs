//! 查看记录 Handler

use crate::db::models::entry::EntryListQuery;
use crate::db::repository::EntryRepository;
use crate::intent::ExecutionResult;
use crate::skill::handler::{ExecutionContext, ExecuteFuture, SkillHandler};

/// 查看记录 Handler
pub struct ListEntriesHandler;

impl SkillHandler for ListEntriesHandler {
    fn skill_id(&self) -> &str {
        "builtin.list_entries"
    }

    fn execute<'a>(
        &'a self,
        ctx: &'a ExecutionContext,
        arguments: &'a serde_json::Value,
    ) -> ExecuteFuture<'a> {
        Box::pin(async move {
            let conn = ctx.db.get_conn()?;
            
            // 解析参数
            let entry_type = arguments.get("entry_type").and_then(|v| v.as_str());
            let limit = arguments.get("limit")
                .and_then(|v| v.as_i64())
                .unwrap_or(20) as i32;
            
            let query = EntryListQuery {
                entry_type: entry_type.map(|s| s.to_string()),
                page: Some(1),
                page_size: Some(limit),
                ..Default::default()
            };
            
            let result = EntryRepository::list(&conn, &query)?;
            let count = result.entries.len();
            let total = result.total;
            
            // 生成友好消息
            let message = if count == 0 {
                "暂时没有记录。".to_string()
            } else {
                let mut msg = format!("共 {} 条记录：\n\n", total);
                
                for (i, entry) in result.entries.iter().take(10).enumerate() {
                    let preview: String = entry.content.chars().take(50).collect();
                    let ellipsis = if entry.content.chars().count() > 50 { "..." } else { "" };
                    
                    let type_icon = match entry.entry_type.as_str() {
                        "task" => "📋",
                        "idea" => "💡",
                        "diary" => "📔",
                        "knowledge" => "📚",
                        "emotion" => "💭",
                        _ => "📝",
                    };
                    
                    msg.push_str(&format!("{}. {} {}{}\n", i + 1, type_icon, preview, ellipsis));
                }
                
                if total > 10 {
                    msg.push_str(&format!("\n还有 {} 条记录未显示。", total - 10));
                }
                
                msg
            };
            
            Ok(ExecutionResult {
                success: true,
                message,
                data: Some(serde_json::json!({
                    "type": "entry_list",
                    "count": count,
                    "total": total,
                    "entries": result.entries.iter().map(|e| serde_json::json!({
                        "id": e.id,
                        "content": e.content,
                        "entry_type": e.entry_type,
                        "created_at": e.created_at,
                    })).collect::<Vec<_>>(),
                })),
                suggestions: if count > 0 {
                    vec!["记录新想法".to_string(), "搜索记录".to_string()]
                } else {
                    vec!["记录一个想法".to_string()]
                },
            })
        })
    }
}

//! 搜索 Handler

use crate::db::models::entry::EntryListQuery;
use crate::db::repository::EntryRepository;
use crate::intent::ExecutionResult;
use crate::skill::handler::{ExecutionContext, ExecuteFuture, SkillHandler};

/// 搜索 Handler
pub struct SearchHandler;

impl SkillHandler for SearchHandler {
    fn skill_id(&self) -> &str {
        "builtin.search"
    }

    fn execute<'a>(
        &'a self,
        ctx: &'a ExecutionContext,
        arguments: &'a serde_json::Value,
    ) -> ExecuteFuture<'a> {
        Box::pin(async move {
            let conn = ctx.db.get_conn()?;
            
            // 解析参数
            let query_str = arguments.get("query")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let limit = arguments.get("limit")
                .and_then(|v| v.as_i64())
                .unwrap_or(20) as i32;
            
            let query = EntryListQuery {
                keyword: Some(query_str.to_string()),
                page: Some(1),
                page_size: Some(limit),
                ..Default::default()
            };
            
            let result = EntryRepository::list(&conn, &query)?;
            let count = result.entries.len();
            let total = result.total;
            
            // 生成友好消息
            let message = if count == 0 {
                format!("没有找到关于「{}」的记录。", query_str)
            } else {
                let mut msg = format!("找到 {} 条关于「{}」的记录：\n\n", total, query_str);
                
                for (i, entry) in result.entries.iter().take(5).enumerate() {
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
                
                if total > 5 {
                    msg.push_str(&format!("\n还有 {} 条记录未显示。", total - 5));
                }
                
                msg
            };
            
            Ok(ExecutionResult {
                success: true,
                message,
                data: Some(serde_json::json!({
                    "type": "search_result",
                    "query": query_str,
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
                    vec!["查看更多".to_string(), "换个关键词".to_string()]
                } else {
                    vec!["换个关键词".to_string(), "查看所有记录".to_string()]
                },
            })
        })
    }
}

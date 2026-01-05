//! 意图路由器 (旧版，已废弃)
//!
//! **⚠️ DEPRECATED**: 此模块已废弃，请使用新的 SkillRouter + SkillExecutor 系统
//!
//! 新架构：
//! - 路由：`crate::skill::router::SkillRouter`
//! - 执行：`crate::skill::executor::SkillExecutor`
//!
//! 此模块暂时保留以保持向后兼容，将在未来版本中移除。
//!
//! ---
//! 原始说明：
//! 将解析出的意图路由到对应的处理器执行

use crate::error::AppResult;
use crate::db::Database;
use crate::db::models::entry::{Entry, EntryListQuery};
use crate::db::models::task::TaskListQuery;
use crate::db::repository::{EntryRepository, TaskRepository};
use crate::llm::cloud::bailian::{BailianClient, Message, get_api_key_from_env};
use super::types::*;

/// 意图路由器
pub struct IntentRouter;

impl IntentRouter {
    pub fn new() -> Self {
        Self
    }
    
    /// 执行意图
    pub async fn execute(&self, intent: &Intent, db: Option<&Database>) -> AppResult<ExecutionResult> {
        match intent {
            Intent::CreateEntry { content, entry_type, security_level } => {
                self.handle_create_entry(content, entry_type.as_ref(), *security_level, db).await
            }
            Intent::Search { query, filters } => {
                self.handle_search(query, filters.as_ref(), db).await
            }
            Intent::ManageTask { action, task_id, content } => {
                self.handle_task(action, task_id.as_deref(), content.as_deref(), db).await
            }
            Intent::GetInsight { topic, time_range } => {
                self.handle_insight(topic.as_deref(), time_range.as_deref(), db).await
            }
            Intent::SystemCommand { command } => {
                self.handle_system_command(command).await
            }
            Intent::Conversation { message } => {
                self.handle_conversation(message).await
            }
            Intent::Help { topic } => {
                self.handle_help(topic.as_deref()).await
            }
        }
    }
    
    /// 处理创建记录
    async fn handle_create_entry(
        &self,
        content: &str,
        entry_type: Option<&EntryType>,
        security_level: Option<i32>,
        db: Option<&Database>,
    ) -> AppResult<ExecutionResult> {
        if let Some(db) = db {
            let entry_type_str = entry_type
                .map(|t| match t {
                    EntryType::Idea => "idea",
                    EntryType::Task => "task",
                    EntryType::Diary => "diary",
                    EntryType::Knowledge => "knowledge",
                    EntryType::Emotion => "emotion",
                    EntryType::Note => "note",
                })
                .unwrap_or("note");
            
            let level = security_level.unwrap_or(1) as u8;
            let now = chrono::Utc::now().timestamp_millis();
            let id = uuid::Uuid::new_v4().to_string();
            
            let entry = Entry {
                id: id.clone(),
                content: content.to_string(),
                security_level: level,
                entry_type: entry_type_str.to_string(),
                status: "active".to_string(),
                created_at: now,
                updated_at: now,
                deleted_at: None,
                version: 1,
            };
            
            let conn = db.get_conn()?;
            let content_cipher = content.as_bytes();
            
            match EntryRepository::create(&conn, &entry, content_cipher) {
                Ok(_) => {
                    Ok(ExecutionResult {
                        success: true,
                        message: "已记录".to_string(),
                        data: Some(serde_json::json!({
                            "id": entry.id,
                            "content": content,
                            "entry_type": entry_type_str,
                        })),
                        suggestions: vec![
                            "继续记录".to_string(),
                            "查看记录".to_string(),
                        ],
                    })
                }
                Err(e) => {
                    Ok(ExecutionResult {
                        success: false,
                        message: format!("记录失败: {}", e),
                        data: None,
                        suggestions: vec!["重试".to_string()],
                    })
                }
            }
        } else {
            Ok(ExecutionResult {
                success: false,
                message: "数据库未初始化".to_string(),
                data: None,
                suggestions: vec![],
            })
        }
    }
    
    /// 处理搜索
    async fn handle_search(
        &self,
        query: &str,
        _filters: Option<&SearchFilters>,
        db: Option<&Database>,
    ) -> AppResult<ExecutionResult> {
        if let Some(db) = db {
            let conn = db.get_conn()?;
            
            let list_query = EntryListQuery {
                keyword: Some(query.to_string()),
                page: Some(1),
                page_size: Some(20),
                ..Default::default()
            };
            
            match EntryRepository::list(&conn, &list_query) {
                Ok(result) => {
                    let count = result.entries.len();
                    let total = result.total;
                    
                    // 生成友好的消息，包含记录摘要
                    let message = if count == 0 {
                        format!("没有找到关于「{}」的记录。", query)
                    } else {
                        let mut msg = format!("找到 {} 条相关记录：\n\n", total);
                        
                        // 显示前5条记录的摘要
                        let display_count = std::cmp::min(count, 5);
                        for (i, entry) in result.entries.iter().take(display_count).enumerate() {
                            // 截取内容摘要，最多50字符
                            let content_preview: String = entry.content
                                .chars()
                                .take(50)
                                .collect();
                            let ellipsis = if entry.content.chars().count() > 50 { "..." } else { "" };
                            
                            // 格式化类型标签
                            let type_label = match entry.entry_type.as_str() {
                                "task" => "📋 任务",
                                "note" => "📝 笔记",
                                "idea" => "💡 想法",
                                "diary" => "📔 日记",
                                "knowledge" => "📚 知识",
                                "emotion" => "💭 情感",
                                _ => "📄 记录",
                            };
                            
                            msg.push_str(&format!("{}. {} {}{}\n", i + 1, type_label, content_preview, ellipsis));
                        }
                        
                        // 如果还有更多记录
                        if total > display_count as i64 {
                            msg.push_str(&format!("\n还有 {} 条记录未显示，可以使用更具体的关键词缩小范围。", total - display_count as i64));
                        }
                        
                        msg
                    };
                    
                    Ok(ExecutionResult {
                        success: true,
                        message,
                        data: Some(serde_json::json!({
                            "type": "search_result",
                            "count": count,
                            "total": result.total,
                            "query": query,
                            "entries": result.entries.iter().map(|e| serde_json::json!({
                                "id": e.id,
                                "content": e.content,
                                "entry_type": e.entry_type,
                                "created_at": e.created_at,
                            })).collect::<Vec<_>>(),
                        })),
                        suggestions: if count > 0 {
                            vec!["查看更多".to_string(), "新的搜索".to_string()]
                        } else {
                            vec!["换个关键词".to_string(), "查看所有记录".to_string()]
                        },
                    })
                }
                Err(e) => {
                    Ok(ExecutionResult {
                        success: false,
                        message: format!("搜索时出了点问题：{}", e),
                        data: None,
                        suggestions: vec!["重试".to_string()],
                    })
                }
            }
        } else {
            Ok(ExecutionResult {
                success: false,
                message: "数据库尚未准备好，请稍后再试。".to_string(),
                data: None,
                suggestions: vec![],
            })
        }
    }
    
    /// 处理任务操作
    async fn handle_task(
        &self,
        action: &TaskAction,
        task_id: Option<&str>,
        content: Option<&str>,
        db: Option<&Database>,
    ) -> AppResult<ExecutionResult> {
        match action {
            TaskAction::Create => {
                if let Some(content) = content {
                    // 创建任务（通过 entry）
                    let result = self.handle_create_entry(
                        content, 
                        Some(&EntryType::Task), 
                        Some(1), 
                        db
                    ).await?;
                    
                    // 修改返回消息，明确是任务
                    Ok(ExecutionResult {
                        success: result.success,
                        message: if result.success { 
                            format!("任务已创建：{}", content) 
                        } else { 
                            result.message 
                        },
                        data: result.data,
                        suggestions: vec!["查看任务".to_string(), "继续创建".to_string()],
                    })
                } else {
                    Ok(ExecutionResult {
                        success: false,
                        message: "请告诉我任务内容，例如：创建任务 完成项目报告".to_string(),
                        data: None,
                        suggestions: vec!["查看我的任务".to_string(), "帮助".to_string()],
                    })
                }
            }
            TaskAction::List => {
                if let Some(db) = db {
                    let conn = db.get_conn()?;
                    
                    // P1-1 修复：从 tasks 表查询，而不是从 entries 表查询
                    let list_query = TaskListQuery {
                        status: None, // 查询所有状态的任务
                        limit: Some(50),
                        offset: Some(0),
                        ..Default::default()
                    };
                    
                    match TaskRepository::list(&conn, &list_query) {
                        Ok(tasks) => {
                            let count = tasks.len();
                            let total = count as i64;
                            
                            // 生成友好的消息，包含任务列表
                            let message = if count == 0 {
                                "暂时没有任务。".to_string()
                            } else {
                                let mut msg = format!("共 {} 个任务：\n\n", total);
                                
                                // 显示前10条任务
                                let display_count = std::cmp::min(count, 10);
                                for (i, task) in tasks.iter().take(display_count).enumerate() {
                                    // 截取内容摘要，最多50字符
                                    let title_preview: String = task.title
                                        .chars()
                                        .take(50)
                                        .collect();
                                    let ellipsis = if task.title.chars().count() > 50 { "..." } else { "" };
                                    
                                    // 显示任务状态图标
                                    let status_icon = match task.status.as_str() {
                                        "completed" => "✅",
                                        "in_progress" => "🔄",
                                        "cancelled" => "❌",
                                        _ => "⬜", // pending
                                    };
                                    
                                    msg.push_str(&format!("{}. {} {}{}\n", i + 1, status_icon, title_preview, ellipsis));
                                }
                                
                                // 如果还有更多任务
                                if total > display_count as i64 {
                                    msg.push_str(&format!("\n还有 {} 个任务未显示。", total - display_count as i64));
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
                                        "content": t.title, // 向后兼容：保留 content 字段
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
                        Err(e) => {
                            Ok(ExecutionResult {
                                success: false,
                                message: format!("获取任务时出了点问题：{}", e),
                                data: None,
                                suggestions: vec!["重试".to_string()],
                            })
                        }
                    }
                } else {
                    Ok(ExecutionResult {
                        success: false,
                        message: "数据库尚未准备好，请稍后再试。".to_string(),
                        data: None,
                        suggestions: vec![],
                    })
                }
            }
            TaskAction::Complete => {
                Ok(ExecutionResult {
                    success: false,
                    message: format!("完成任务: {:?}", task_id),
                    data: None,
                    suggestions: vec![],
                })
            }
            _ => {
                Ok(ExecutionResult {
                    success: false,
                    message: "暂不支持该操作".to_string(),
                    data: None,
                    suggestions: vec![],
                })
            }
        }
    }
    
    /// 处理洞察请求
    async fn handle_insight(
        &self,
        _topic: Option<&str>,
        _time_range: Option<&str>,
        _db: Option<&Database>,
    ) -> AppResult<ExecutionResult> {
        Ok(ExecutionResult {
            success: true,
            message: "洞察功能开发中...".to_string(),
            data: None,
            suggestions: vec!["查看记录".to_string()],
        })
    }
    
    /// 处理系统命令
    async fn handle_system_command(&self, command: &SystemCommand) -> AppResult<ExecutionResult> {
        match command {
            SystemCommand::OpenSettings => {
                Ok(ExecutionResult {
                    success: true,
                    message: "打开设置".to_string(),
                    data: Some(serde_json::json!({ "action": "navigate", "target": "/settings" })),
                    suggestions: vec![],
                })
            }
            SystemCommand::Sync => {
                Ok(ExecutionResult {
                    success: true,
                    message: "开始同步...".to_string(),
                    data: Some(serde_json::json!({ "action": "sync" })),
                    suggestions: vec![],
                })
            }
            SystemCommand::Lock => {
                Ok(ExecutionResult {
                    success: true,
                    message: "应用已锁定".to_string(),
                    data: Some(serde_json::json!({ "action": "lock" })),
                    suggestions: vec![],
                })
            }
            SystemCommand::ShowMain => {
                Ok(ExecutionResult {
                    success: true,
                    message: "显示主窗口".to_string(),
                    data: Some(serde_json::json!({ "action": "show_main" })),
                    suggestions: vec![],
                })
            }
            SystemCommand::HideAICommand => {
                Ok(ExecutionResult {
                    success: true,
                    message: "".to_string(),
                    data: Some(serde_json::json!({ "action": "hide_ai_command" })),
                    suggestions: vec![],
                })
            }
        }
    }
    
    /// 处理对话 - 调用 LLM 生成回复
    async fn handle_conversation(&self, message: &str) -> AppResult<ExecutionResult> {
        // 尝试调用 LLM 生成回复
        match get_api_key_from_env() {
            Some(api_key) => {
                let client = BailianClient::new(&api_key);
                
                // 构建对话消息
                let messages = vec![
                    Message {
                        role: "system".to_string(),
                        content: "你是 HyperAssist 的 AI 助手，一个智能的个人信息管理工具。你可以帮助用户记录想法、搜索信息、管理任务。请用简洁友好的方式回复用户。".to_string(),
                    },
                    Message {
                        role: "user".to_string(),
                        content: message.to_string(),
                    },
                ];
                
                // 使用 qwen-turbo 进行对话（初级模型）
                match client.chat("qwen-turbo", messages, 0.7, Some(500)).await {
                    Ok((response, _usage)) => {
                        Ok(ExecutionResult {
                            success: true,
                            message: response,
                            data: Some(serde_json::json!({ "type": "conversation", "model": "qwen-turbo" })),
                            suggestions: vec![
                                "记录这个想法".to_string(),
                                "继续对话".to_string(),
                            ],
                        })
                    }
                    Err(e) => {
                        tracing::warn!("LLM 调用失败，使用简单回复: {}", e);
                        Ok(ExecutionResult {
                            success: true,
                            message: format!("收到您的消息: {}\n\n(LLM 暂时不可用，请稍后再试)", message),
                            data: Some(serde_json::json!({ "type": "conversation", "llm_error": true })),
                            suggestions: vec![
                                "记录这个想法".to_string(),
                                "搜索相关内容".to_string(),
                            ],
                        })
                    }
                }
            }
            None => {
                // 没有配置 API Key，返回提示
                Ok(ExecutionResult {
                    success: true,
                    message: format!("收到您的消息: {}\n\n(提示: 请配置 BAILIAN_API_KEY 环境变量以启用 AI 对话功能)", message),
                    data: Some(serde_json::json!({ "type": "conversation", "llm_available": false })),
                    suggestions: vec![
                        "记录这个想法".to_string(),
                        "搜索相关内容".to_string(),
                    ],
                })
            }
        }
    }
    
    /// 处理帮助
    async fn handle_help(&self, topic: Option<&str>) -> AppResult<ExecutionResult> {
        let help_text = match topic {
            Some("search") | Some("搜索") => {
                r#"🔍 搜索帮助

我可以帮你在记录中搜索任何内容，你只需要告诉我关键词：

• "找一下关于会议的记录"
• "搜索上周的笔记"
• "有没有关于项目的内容"

我会列出相关的记录，并显示摘要供你快速浏览。"#.to_string()
            }
            Some("task") | Some("任务") => {
                r#"✅ 任务帮助

我可以帮你管理任务：

• "创建一个任务：完成项目文档"
• "我有什么任务"
• "查看待办事项"

告诉我你想做什么，我会帮你处理。"#.to_string()
            }
            Some("record") | Some("记录") | Some("笔记") => {
                r#"📝 记录帮助

我可以帮你记录各种内容：

• "记录：今天学了新技术"
• "记一个想法：优化用户体验"
• "我想记下这个：会议要点..."

你的记录会被安全地保存，随时可以搜索回顾。"#.to_string()
            }
            _ => {
                r#"👋 你好！我是 HyperAssist，你的智能个人助手。

我可以帮你：
📝 记录想法 - 直接告诉我你想记什么
🔍 搜索信息 - 问我"找找关于XX的内容"
✅ 管理任务 - 说"创建任务..."或"我有什么任务"
💡 获取洞察 - 问我"总结一下本周"

只需要用自然语言和我交流，不需要记忆任何命令。

有什么我可以帮你的吗？"#.to_string()
            }
        };
        
        Ok(ExecutionResult {
            success: true,
            message: help_text,
            data: Some(serde_json::json!({
                "type": "help",
                "topic": topic,
            })),
            suggestions: vec![
                "记录一个想法".to_string(),
                "搜索我的笔记".to_string(),
                "查看任务".to_string(),
            ],
        })
    }
}

impl Default for IntentRouter {
    fn default() -> Self {
        Self::new()
    }
}

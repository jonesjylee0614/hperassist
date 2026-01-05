//! Executors - 读写隔离的执行器
//!
//! - ReadExecutor：只读，允许直接查库/读索引/聚合
//! - WriteExecutor：写入，走领域服务 + 事务 + 审计

use super::types::*;
use crate::db::Database;
use crate::db::models::entry::{Entry, EntryListQuery};
use crate::db::repository::EntryRepository;
use crate::error::{AppError, AppResult};
use std::sync::Arc;

// ============================================================================
// ReadExecutor - 只读执行器
// ============================================================================

/// 只读执行器
pub struct ReadExecutor {
    db: Arc<Database>,
}

impl ReadExecutor {
    pub fn new(db: Arc<Database>) -> Self {
        Self { db }
    }

    /// 执行读操作
    pub async fn execute(&self, plan: &Plan) -> AppResult<ExecutionResult> {
        // 确保是读操作
        if plan.intent_kind != IntentKind::Read {
            return Err(AppError::InvalidInput(
                "ReadExecutor 只能执行 READ 操作".to_string(),
            ));
        }

        let operation = plan.read_operation.ok_or_else(|| {
            AppError::InvalidInput("缺少 read_operation".to_string())
        })?;

        match operation {
            ReadOperation::List => self.execute_list(plan).await,
            ReadOperation::Get => self.execute_get(plan).await,
            ReadOperation::Search => self.execute_search(plan).await,
            ReadOperation::Aggregate => self.execute_aggregate(plan).await,
        }
    }

    /// 列表查询
    async fn execute_list(&self, plan: &Plan) -> AppResult<ExecutionResult> {
        let conn = self.db.get_conn()?;

        // 构建查询
        let filters = plan.target.filters.as_ref();
        let query = EntryListQuery {
            entry_type: Some(plan.target.resource_type.to_string()),
            keyword: filters.and_then(|f| f.keyword.clone()),
            status: filters.and_then(|f| f.status.clone()),
            page: filters.and_then(|f| f.page).map(|p| p as i32),
            page_size: filters.and_then(|f| f.page_size).map(|p| p as i32),
            ..Default::default()
        };

        let result = EntryRepository::list(&conn, &query)?;

        // 生成友好消息
        let count = result.entries.len();
        let total = result.total;
        let resource_name = match plan.target.resource_type {
            ResourceType::Task => "任务",
            ResourceType::Entry => "记录",
            ResourceType::CalendarEvent => "日程",
            ResourceType::Setting => "设置",
        };

        let message = if count == 0 {
            format!("暂时没有{}。", resource_name)
        } else {
            let mut msg = format!("共 {} 个{}：\n\n", total, resource_name);
            for (i, entry) in result.entries.iter().take(10).enumerate() {
                let preview: String = entry.content.chars().take(50).collect();
                let ellipsis = if entry.content.chars().count() > 50 { "..." } else { "" };
                msg.push_str(&format!("{}. {}{}\n", i + 1, preview, ellipsis));
            }
            if total > 10 {
                msg.push_str(&format!("\n还有 {} 个未显示。", total - 10));
            }
            msg
        };

        Ok(ExecutionResult {
            success: true,
            message,
            data: Some(serde_json::json!({
                "type": "list",
                "resource_type": plan.target.resource_type.to_string(),
                "count": count,
                "total": result.total,
                "items": result.entries.iter().map(|e| serde_json::json!({
                    "id": e.id,
                    "content": e.content,
                    "entry_type": e.entry_type,
                    "created_at": e.created_at,
                })).collect::<Vec<_>>(),
            })),
            suggestions: if count > 0 {
                vec![
                    format!("创建新{}", resource_name),
                    "搜索".to_string(),
                ]
            } else {
                vec![format!("创建一个{}", resource_name)]
            },
            next_question: None,
        })
    }

    /// 获取单个
    async fn execute_get(&self, plan: &Plan) -> AppResult<ExecutionResult> {
        let resource_id = plan.target.resource_id.as_ref().ok_or_else(|| {
            AppError::InvalidInput("GET 操作需要 resource_id".to_string())
        })?;

        let conn = self.db.get_conn()?;
        let entry = EntryRepository::get(&conn, resource_id)?;

        let resource_name = match plan.target.resource_type {
            ResourceType::Task => "任务",
            ResourceType::Entry => "记录",
            ResourceType::CalendarEvent => "日程",
            ResourceType::Setting => "设置",
        };

        Ok(ExecutionResult {
            success: true,
            message: format!("{}详情：\n\n{}", resource_name, entry.content),
            data: Some(serde_json::json!({
                "type": "detail",
                "resource_type": plan.target.resource_type.to_string(),
                "item": {
                    "id": entry.id,
                    "content": entry.content,
                    "entry_type": entry.entry_type,
                    "status": entry.status,
                    "created_at": entry.created_at,
                    "updated_at": entry.updated_at,
                }
            })),
            suggestions: vec![
                format!("修改这个{}", resource_name),
                format!("删除这个{}", resource_name),
            ],
            next_question: None,
        })
    }

    /// 搜索
    async fn execute_search(&self, plan: &Plan) -> AppResult<ExecutionResult> {
        let keyword = plan
            .target
            .filters
            .as_ref()
            .and_then(|f| f.keyword.clone())
            .unwrap_or_default();

        let conn = self.db.get_conn()?;
        let query = EntryListQuery {
            keyword: Some(keyword.clone()),
            page: Some(1),
            page_size: Some(20),
            ..Default::default()
        };

        let result = EntryRepository::list(&conn, &query)?;

        let count = result.entries.len();
        let message = if count == 0 {
            format!("没有找到关于「{}」的记录。", keyword)
        } else {
            let mut msg = format!("找到 {} 条关于「{}」的记录：\n\n", result.total, keyword);
            for (i, entry) in result.entries.iter().take(5).enumerate() {
                let preview: String = entry.content.chars().take(50).collect();
                let ellipsis = if entry.content.chars().count() > 50 { "..." } else { "" };
                msg.push_str(&format!("{}. {}{}\n", i + 1, preview, ellipsis));
            }
            if result.total > 5 {
                msg.push_str(&format!("\n还有 {} 条未显示。", result.total - 5));
            }
            msg
        };

        Ok(ExecutionResult {
            success: true,
            message,
            data: Some(serde_json::json!({
                "type": "search_result",
                "query": keyword,
                "count": count,
                "total": result.total,
                "items": result.entries.iter().map(|e| serde_json::json!({
                    "id": e.id,
                    "content": e.content,
                    "entry_type": e.entry_type,
                    "created_at": e.created_at,
                })).collect::<Vec<_>>(),
            })),
            suggestions: if count > 0 {
                vec!["查看更多".to_string(), "换个关键词".to_string()]
            } else {
                vec!["换个关键词".to_string()]
            },
            next_question: None,
        })
    }

    /// 聚合统计
    async fn execute_aggregate(&self, _plan: &Plan) -> AppResult<ExecutionResult> {
        let conn = self.db.get_conn()?;

        // 简单统计：各类型数量
        let query = EntryListQuery {
            page: Some(1),
            page_size: Some(1),
            ..Default::default()
        };

        let result = EntryRepository::list(&conn, &query)?;

        Ok(ExecutionResult {
            success: true,
            message: format!("共有 {} 条记录", result.total),
            data: Some(serde_json::json!({
                "type": "aggregate",
                "total": result.total,
            })),
            suggestions: vec!["查看详情".to_string()],
            next_question: None,
        })
    }
}

// ============================================================================
// WriteExecutor - 写入执行器
// ============================================================================

/// 写入执行器
pub struct WriteExecutor {
    db: Arc<Database>,
}

impl WriteExecutor {
    pub fn new(db: Arc<Database>) -> Self {
        Self { db }
    }

    /// 执行写操作
    pub async fn execute(&self, plan: &Plan, confirmation_token: Option<&str>) -> AppResult<ExecutionResult> {
        // 确保是写操作
        if plan.intent_kind != IntentKind::Write {
            return Err(AppError::InvalidInput(
                "WriteExecutor 只能执行 WRITE 操作".to_string(),
            ));
        }

        let operation = plan.write_operation.ok_or_else(|| {
            AppError::InvalidInput("缺少 write_operation".to_string())
        })?;

        // 验证 Plan
        plan.validate()
            .map_err(|e| AppError::InvalidInput(e.to_string()))?;

        match operation {
            WriteOperation::Create => self.execute_create(plan).await,
            WriteOperation::Update => self.execute_update(plan).await,
            WriteOperation::Delete => self.execute_delete(plan, confirmation_token).await,
            WriteOperation::Complete => self.execute_complete(plan).await,
        }
    }

    /// 创建
    async fn execute_create(&self, plan: &Plan) -> AppResult<ExecutionResult> {
        let conn = self.db.get_conn()?;

        let now = chrono::Utc::now().timestamp_millis();
        let id = uuid::Uuid::new_v4().to_string();

        // 提取内容
        let content = plan.args.get("content")
            .or_else(|| plan.args.get("title"))
            .and_then(|v| v.as_str())
            .unwrap_or("");

        let entry_type = match plan.target.resource_type {
            ResourceType::Task => "task",
            ResourceType::CalendarEvent => "calendar_event",
            _ => "note",
        };

        let entry = Entry {
            id: id.clone(),
            content: content.to_string(),
            security_level: 1,
            entry_type: entry_type.to_string(),
            status: "active".to_string(),
            created_at: now,
            updated_at: now,
            deleted_at: None,
            version: 1,
        };

        let content_cipher = content.as_bytes();
        EntryRepository::create(&conn, &entry, content_cipher)?;

        // 记录审计日志
        self.audit_log(&conn, "CREATE", &id, &plan.target.resource_type.to_string())?;

        let resource_name = match plan.target.resource_type {
            ResourceType::Task => "任务",
            ResourceType::Entry => "记录",
            ResourceType::CalendarEvent => "日程",
            ResourceType::Setting => "设置",
        };

        Ok(ExecutionResult {
            success: true,
            message: format!("{}已创建：{}", resource_name, content),
            data: Some(serde_json::json!({
                "type": "created",
                "resource_type": plan.target.resource_type.to_string(),
                "id": id,
                "content": content,
            })),
            suggestions: vec![
                format!("查看我的{}", resource_name),
                format!("继续创建{}", resource_name),
            ],
            next_question: None,
        })
    }

    /// 更新
    async fn execute_update(&self, plan: &Plan) -> AppResult<ExecutionResult> {
        let resource_id = plan.target.resource_id.as_ref().ok_or_else(|| {
            AppError::InvalidInput("UPDATE 操作需要 resource_id".to_string())
        })?;

        let conn = self.db.get_conn()?;
        
        // 获取原有记录
        let mut entry = EntryRepository::get(&conn, resource_id)?;

        // 更新字段
        if let Some(content) = plan.args.get("content").or_else(|| plan.args.get("title")) {
            if let Some(c) = content.as_str() {
                entry.content = c.to_string();
            }
        }
        if let Some(status) = plan.args.get("status") {
            if let Some(s) = status.as_str() {
                entry.status = s.to_string();
            }
        }

        entry.updated_at = chrono::Utc::now().timestamp_millis();
        entry.version += 1;

        let content_cipher = entry.content.as_bytes();
        EntryRepository::update(&conn, &entry, Some(content_cipher))?;

        // 记录审计日志
        self.audit_log(&conn, "UPDATE", resource_id, &plan.target.resource_type.to_string())?;

        let resource_name = match plan.target.resource_type {
            ResourceType::Task => "任务",
            ResourceType::Entry => "记录",
            ResourceType::CalendarEvent => "日程",
            ResourceType::Setting => "设置",
        };

        Ok(ExecutionResult {
            success: true,
            message: format!("{}已更新", resource_name),
            data: Some(serde_json::json!({
                "type": "updated",
                "resource_type": plan.target.resource_type.to_string(),
                "id": resource_id,
            })),
            suggestions: vec![format!("查看这个{}", resource_name)],
            next_question: None,
        })
    }

    /// 删除
    async fn execute_delete(&self, plan: &Plan, confirmation_token: Option<&str>) -> AppResult<ExecutionResult> {
        let resource_id = plan.target.resource_id.as_ref().ok_or_else(|| {
            AppError::InvalidInput("DELETE 操作需要 resource_id".to_string())
        })?;

        // 验证确认令牌（高风险操作）
        if confirmation_token.is_none() && plan.requires_confirmation {
            return Err(AppError::InvalidInput("删除操作需要确认".to_string()));
        }

        let conn = self.db.get_conn()?;

        // 执行软删除
        let now = chrono::Utc::now().timestamp_millis();
        conn.execute(
            "UPDATE entries SET deleted_at = ?, status = 'deleted' WHERE id = ?",
            rusqlite::params![now, resource_id],
        )?;

        // 记录审计日志
        self.audit_log(&conn, "DELETE", resource_id, &plan.target.resource_type.to_string())?;

        let resource_name = match plan.target.resource_type {
            ResourceType::Task => "任务",
            ResourceType::Entry => "记录",
            ResourceType::CalendarEvent => "日程",
            ResourceType::Setting => "设置",
        };

        Ok(ExecutionResult {
            success: true,
            message: format!("{}已删除", resource_name),
            data: Some(serde_json::json!({
                "type": "deleted",
                "resource_type": plan.target.resource_type.to_string(),
                "id": resource_id,
            })),
            suggestions: vec![format!("查看我的{}", resource_name)],
            next_question: None,
        })
    }

    /// 完成
    async fn execute_complete(&self, plan: &Plan) -> AppResult<ExecutionResult> {
        let resource_id = plan.target.resource_id.as_ref().ok_or_else(|| {
            AppError::InvalidInput("COMPLETE 操作需要 resource_id".to_string())
        })?;

        let conn = self.db.get_conn()?;

        // 更新状态为已完成
        let now = chrono::Utc::now().timestamp_millis();
        conn.execute(
            "UPDATE entries SET status = 'completed', updated_at = ? WHERE id = ?",
            rusqlite::params![now, resource_id],
        )?;

        // 记录审计日志
        self.audit_log(&conn, "COMPLETE", resource_id, &plan.target.resource_type.to_string())?;

        Ok(ExecutionResult {
            success: true,
            message: "任务已完成 🎉".to_string(),
            data: Some(serde_json::json!({
                "type": "completed",
                "resource_type": plan.target.resource_type.to_string(),
                "id": resource_id,
            })),
            suggestions: vec![
                "查看其他任务".to_string(),
                "创建新任务".to_string(),
            ],
            next_question: None,
        })
    }

    /// 记录审计日志
    fn audit_log(
        &self,
        conn: &rusqlite::Connection,
        action: &str,
        target_id: &str,
        target_type: &str,
    ) -> AppResult<()> {
        let id = uuid::Uuid::new_v4().to_string();
        let now = chrono::Utc::now().timestamp_millis();

        conn.execute(
            r#"
            INSERT INTO audit_log (id, action, target_id, target_type, decision, created_at)
            VALUES (?, ?, ?, ?, 'executed', ?)
            "#,
            rusqlite::params![id, action, target_id, target_type, now],
        )?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    // 注：这些测试需要实际的数据库连接
    // 在 CI 中应该使用 mock 或内存数据库

    fn make_list_plan() -> Plan {
        Plan {
            intent_kind: IntentKind::Read,
            read_operation: Some(ReadOperation::List),
            write_operation: None,
            target: Target {
                resource_type: ResourceType::Task,
                resource_id: None,
                filters: Some(TargetFilters {
                    page: Some(1),
                    page_size: Some(10),
                    ..Default::default()
                }),
            },
            args: HashMap::new(),
            requires_confirmation: false,
            reasoning: None,
            confidence: 0.9,
        }
    }

    fn make_create_plan() -> Plan {
        Plan {
            intent_kind: IntentKind::Write,
            read_operation: None,
            write_operation: Some(WriteOperation::Create),
            target: Target {
                resource_type: ResourceType::Task,
                resource_id: None,
                filters: None,
            },
            args: {
                let mut args = HashMap::new();
                args.insert("title".to_string(), serde_json::Value::String("测试任务".to_string()));
                args
            },
            requires_confirmation: false,
            reasoning: None,
            confidence: 0.9,
        }
    }
}

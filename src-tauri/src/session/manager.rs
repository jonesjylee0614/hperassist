//! 会话管理器
//!
//! 负责会话的创建、存储、检索和清理

use std::sync::Arc;
use tokio::sync::RwLock;
use std::collections::HashMap;
use rusqlite::params;

use crate::db::Database;
use crate::error::{AppError, AppResult};
use super::types::{Session, SessionMessage, ListContext, ListItem, ContextualIntent};

/// 会话管理器
pub struct SessionManager {
    /// 内存缓存（热数据）
    cache: RwLock<HashMap<String, Session>>,
    /// 数据库引用
    db: Option<Arc<Database>>,
    /// 最大缓存数量
    max_cache_size: usize,
}

impl SessionManager {
    /// 创建新的会话管理器
    pub fn new() -> Self {
        Self {
            cache: RwLock::new(HashMap::new()),
            db: None,
            max_cache_size: 100,
        }
    }

    /// 使用数据库创建会话管理器
    pub fn with_db(db: Arc<Database>) -> Self {
        Self {
            cache: RwLock::new(HashMap::new()),
            db: Some(db),
            max_cache_size: 100,
        }
    }

    /// 创建新会话
    pub async fn create_session(&self) -> AppResult<Session> {
        let session = Session::new();
        
        // 保存到缓存
        {
            let mut cache = self.cache.write().await;
            cache.insert(session.id.clone(), session.clone());
            
            // 清理过期的缓存
            self.cleanup_cache(&mut cache);
        }
        
        // 保存到数据库
        if let Some(db) = &self.db {
            self.save_to_db(&session, db)?;
        }
        
        Ok(session)
    }

    /// 获取或创建会话
    pub async fn get_or_create(&self, session_id: Option<&str>) -> AppResult<Session> {
        match session_id {
            Some(id) => {
                match self.get_session(id).await {
                    Ok(session) => Ok(session),
                    Err(_) => self.create_session().await,
                }
            }
            None => self.create_session().await,
        }
    }

    /// 获取会话
    pub async fn get_session(&self, session_id: &str) -> AppResult<Session> {
        // 先从缓存获取
        {
            let cache = self.cache.read().await;
            if let Some(session) = cache.get(session_id) {
                if !session.is_expired() {
                    return Ok(session.clone());
                }
            }
        }
        
        // 从数据库获取
        if let Some(db) = &self.db {
            if let Ok(session) = self.load_from_db(session_id, db) {
                if !session.is_expired() {
                    // 放入缓存
                    let mut cache = self.cache.write().await;
                    cache.insert(session_id.to_string(), session.clone());
                    return Ok(session);
                }
            }
        }
        
        Err(AppError::NotFound(format!("Session not found: {}", session_id)))
    }

    /// 更新会话
    pub async fn update_session(&self, session: &Session) -> AppResult<()> {
        // 更新缓存
        {
            let mut cache = self.cache.write().await;
            cache.insert(session.id.clone(), session.clone());
        }
        
        // 更新数据库
        if let Some(db) = &self.db {
            self.save_to_db(session, db)?;
        }
        
        Ok(())
    }

    /// 添加用户消息到会话
    pub async fn add_user_message(&self, session_id: &str, content: &str) -> AppResult<Session> {
        let mut session = self.get_session(session_id).await?;
        session.add_message(SessionMessage::user(content));
        self.update_session(&session).await?;
        Ok(session)
    }

    /// 添加助手消息到会话
    pub async fn add_assistant_message(
        &self,
        session_id: &str,
        content: &str,
        skill_id: Option<&str>,
    ) -> AppResult<Session> {
        let mut session = self.get_session(session_id).await?;
        let mut msg = SessionMessage::assistant(content);
        if let Some(sid) = skill_id {
            msg = msg.with_skill(sid);
        }
        session.add_message(msg);
        self.update_session(&session).await?;
        Ok(session)
    }

    /// 设置列表上下文
    pub async fn set_list_context(
        &self,
        session_id: &str,
        context: ListContext,
    ) -> AppResult<Session> {
        let mut session = self.get_session(session_id).await?;
        session.set_list_context(context);
        self.update_session(&session).await?;
        Ok(session)
    }

    /// 清除列表上下文
    pub async fn clear_list_context(&self, session_id: &str) -> AppResult<Session> {
        let mut session = self.get_session(session_id).await?;
        session.clear_list_context();
        self.update_session(&session).await?;
        Ok(session)
    }

    /// 处理上下文感知意图
    /// 
    /// 返回：(是否处理了上下文意图, 选中的列表项, 分页动作)
    pub async fn handle_contextual_intent(
        &self,
        session_id: &str,
        input: &str,
    ) -> AppResult<ContextualAction> {
        let session = self.get_session(session_id).await?;
        let intent = ContextualIntent::parse(input);
        
        // 检查是否有列表上下文
        let list_ctx = match &session.list_context {
            Some(ctx) => ctx,
            None => {
                return Ok(ContextualAction::None);
            }
        };
        
        match intent {
            ContextualIntent::SelectItem { index } => {
                // 选择列表项
                if let Some(item) = list_ctx.get_by_index(index) {
                    Ok(ContextualAction::SelectItem(item.clone()))
                } else {
                    Ok(ContextualAction::InvalidSelection {
                        index,
                        max: list_ctx.items.len(),
                    })
                }
            }
            ContextualIntent::NextPage | ContextualIntent::More => {
                if list_ctx.has_more() {
                    Ok(ContextualAction::NextPage {
                        list_type: list_ctx.list_type.clone(),
                        next_page: list_ctx.current_page + 1,
                        query: list_ctx.query.clone(),
                    })
                } else {
                    Ok(ContextualAction::NoMorePages)
                }
            }
            ContextualIntent::PrevPage => {
                if list_ctx.current_page > 1 {
                    Ok(ContextualAction::PrevPage {
                        list_type: list_ctx.list_type.clone(),
                        prev_page: list_ctx.current_page - 1,
                        query: list_ctx.query.clone(),
                    })
                } else {
                    Ok(ContextualAction::FirstPage)
                }
            }
            ContextualIntent::Back => {
                Ok(ContextualAction::ClearContext)
            }
            ContextualIntent::Confirm => {
                Ok(ContextualAction::Confirm)
            }
            ContextualIntent::Cancel => {
                Ok(ContextualAction::Cancel)
            }
            ContextualIntent::Normal => {
                Ok(ContextualAction::None)
            }
        }
    }

    /// 删除会话
    pub async fn delete_session(&self, session_id: &str) -> AppResult<()> {
        // 从缓存删除
        {
            let mut cache = self.cache.write().await;
            cache.remove(session_id);
        }
        
        // 从数据库删除
        if let Some(db) = &self.db {
            let conn = db.get_conn()?;
            conn.execute("DELETE FROM sessions WHERE id = ?", params![session_id])?;
        }
        
        Ok(())
    }

    /// 清理过期会话
    pub async fn cleanup_expired(&self) -> AppResult<usize> {
        let now = chrono::Utc::now().timestamp_millis();
        let mut count = 0;
        
        // 清理缓存
        {
            let mut cache = self.cache.write().await;
            let expired: Vec<String> = cache
                .iter()
                .filter(|(_, s)| s.is_expired())
                .map(|(id, _)| id.clone())
                .collect();
            
            for id in &expired {
                cache.remove(id);
            }
            count += expired.len();
        }
        
        // 清理数据库
        if let Some(db) = &self.db {
            let conn = db.get_conn()?;
            let deleted = conn.execute(
                "DELETE FROM sessions WHERE expires_at < ?",
                params![now],
            )?;
            count += deleted;
        }
        
        tracing::info!("Cleaned up {} expired sessions", count);
        Ok(count)
    }

    // ========================================================================
    // 私有方法
    // ========================================================================

    /// 清理缓存（移除过期和超量的）
    fn cleanup_cache(&self, cache: &mut HashMap<String, Session>) {
        // 移除过期的
        let expired: Vec<String> = cache
            .iter()
            .filter(|(_, s)| s.is_expired())
            .map(|(id, _)| id.clone())
            .collect();
        
        for id in expired {
            cache.remove(&id);
        }
        
        // 如果超出最大缓存数，移除最旧的
        if cache.len() > self.max_cache_size {
            let mut sessions: Vec<_> = cache.iter()
                .map(|(id, s)| (id.clone(), s.updated_at))
                .collect();
            sessions.sort_by_key(|(_, updated_at)| *updated_at);
            
            let to_remove = cache.len() - self.max_cache_size;
            for (id, _) in sessions.into_iter().take(to_remove) {
                cache.remove(&id);
            }
        }
    }

    /// 保存到数据库
    fn save_to_db(&self, session: &Session, db: &Database) -> AppResult<()> {
        let conn = db.get_conn()?;
        
        let messages_json = serde_json::to_string(&session.messages)
            .map_err(|e| AppError::Internal(format!("Failed to serialize messages: {}", e)))?;
        
        let list_context_json = session.list_context
            .as_ref()
            .map(|ctx| serde_json::to_string(ctx))
            .transpose()
            .map_err(|e| AppError::Internal(format!("Failed to serialize list_context: {}", e)))?;
        
        conn.execute(
            r#"
            INSERT OR REPLACE INTO sessions (id, user_id, messages, list_context, created_at, updated_at, expires_at)
            VALUES (?, ?, ?, ?, ?, ?, ?)
            "#,
            params![
                session.id,
                session.user_id,
                messages_json,
                list_context_json,
                session.created_at,
                session.updated_at,
                session.expires_at,
            ],
        )?;
        
        Ok(())
    }

    /// 从数据库加载
    fn load_from_db(&self, session_id: &str, db: &Database) -> AppResult<Session> {
        let conn = db.get_conn()?;
        
        let session = conn.query_row(
            r#"
            SELECT id, user_id, messages, list_context, created_at, updated_at, expires_at
            FROM sessions
            WHERE id = ?
            "#,
            params![session_id],
            |row| {
                let messages_json: String = row.get(2)?;
                let list_context_json: Option<String> = row.get(3)?;
                
                Ok(Session {
                    id: row.get(0)?,
                    user_id: row.get(1)?,
                    messages: serde_json::from_str(&messages_json).unwrap_or_default(),
                    list_context: list_context_json
                        .and_then(|s| serde_json::from_str(&s).ok()),
                    // pending_intent 只在内存中缓存，不持久化（短期数据，5分钟过期）
                    pending_intent: None,
                    created_at: row.get(4)?,
                    updated_at: row.get(5)?,
                    expires_at: row.get(6)?,
                })
            },
        ).map_err(|_| AppError::NotFound(format!("Session not found: {}", session_id)))?;
        
        Ok(session)
    }

    /// 设置待完成意图
    pub async fn set_pending_intent(
        &self,
        session_id: &str,
        pending_intent: super::types::PendingIntent,
    ) -> AppResult<Session> {
        let mut session = self.get_session(session_id).await?;
        session.set_pending_intent(pending_intent);
        self.update_session(&session).await?;
        Ok(session)
    }

    /// 清除待完成意图
    pub async fn clear_pending_intent(&self, session_id: &str) -> AppResult<Session> {
        let mut session = self.get_session(session_id).await?;
        session.clear_pending_intent();
        self.update_session(&session).await?;
        Ok(session)
    }

    /// 获取待完成意图
    pub async fn get_pending_intent(
        &self,
        session_id: &str,
    ) -> AppResult<Option<super::types::PendingIntent>> {
        let session = self.get_session(session_id).await?;
        Ok(session.get_pending_intent().cloned())
    }

    /// 填充待完成意图的参数
    pub async fn fill_pending_argument(
        &self,
        session_id: &str,
        field: &str,
        value: serde_json::Value,
    ) -> AppResult<Option<super::types::PendingIntent>> {
        let mut session = self.get_session(session_id).await?;
        if let Some(pending) = session.get_pending_intent_mut() {
            pending.fill_argument(field, value);
            let result = pending.clone();
            self.update_session(&session).await?;
            return Ok(Some(result));
        }
        Ok(None)
    }
}

impl Default for SessionManager {
    fn default() -> Self {
        Self::new()
    }
}

/// 上下文动作结果
#[derive(Debug, Clone)]
pub enum ContextualAction {
    /// 无上下文动作（普通意图）
    None,
    /// 选择列表项
    SelectItem(ListItem),
    /// 无效的选择
    InvalidSelection { index: usize, max: usize },
    /// 下一页
    NextPage {
        list_type: String,
        next_page: i32,
        query: Option<String>,
    },
    /// 上一页
    PrevPage {
        list_type: String,
        prev_page: i32,
        query: Option<String>,
    },
    /// 没有更多页了
    NoMorePages,
    /// 已经是第一页
    FirstPage,
    /// 清除上下文
    ClearContext,
    /// 确认
    Confirm,
    /// 取消
    Cancel,
}

impl ContextualAction {
    /// 是否是上下文动作
    pub fn is_contextual(&self) -> bool {
        !matches!(self, Self::None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_session_manager_basic() {
        let manager = SessionManager::new();
        
        // 创建会话
        let session = manager.create_session().await.unwrap();
        assert!(!session.id.is_empty());
        
        // 获取会话
        let retrieved = manager.get_session(&session.id).await.unwrap();
        assert_eq!(retrieved.id, session.id);
        
        // 添加消息
        let updated = manager.add_user_message(&session.id, "Hello").await.unwrap();
        assert_eq!(updated.messages.len(), 1);
        assert_eq!(updated.messages[0].content, "Hello");
    }

    #[tokio::test]
    async fn test_list_context() {
        let manager = SessionManager::new();
        let session = manager.create_session().await.unwrap();
        
        // 设置列表上下文
        let items = vec![
            ListItem::new(1, "id1", "Task 1", "task"),
            ListItem::new(2, "id2", "Task 2", "task"),
        ];
        let ctx = ListContext::new("tasks", items, 10).with_pagination(1, 5);
        manager.set_list_context(&session.id, ctx).await.unwrap();
        
        // 处理选择意图
        let action = manager.handle_contextual_intent(&session.id, "1").await.unwrap();
        match action {
            ContextualAction::SelectItem(item) => {
                assert_eq!(item.id, "id1");
            }
            _ => panic!("Expected SelectItem"),
        }
        
        // 处理分页意图
        let action = manager.handle_contextual_intent(&session.id, "更多").await.unwrap();
        match action {
            ContextualAction::NextPage { next_page, .. } => {
                assert_eq!(next_page, 2);
            }
            _ => panic!("Expected NextPage"),
        }
    }
}


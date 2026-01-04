//! Trace 日志记录器

use std::sync::Arc;
use std::collections::HashMap;
use tokio::sync::RwLock;
use serde::{Deserialize, Serialize};

use super::context::TraceContext;
use crate::db::Database;
use crate::error::AppResult;

/// Trace 日志配置
#[derive(Debug, Clone)]
pub struct TraceLoggerConfig {
    /// 是否启用
    pub enabled: bool,
    /// 是否持久化到数据库
    pub persist_to_db: bool,
    /// 内存缓存最大数量
    pub max_cache_size: usize,
    /// 采样率 (0.0 - 1.0)
    pub sample_rate: f64,
}

impl Default for TraceLoggerConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            persist_to_db: true,
            max_cache_size: 1000,
            sample_rate: 1.0,
        }
    }
}

/// Trace 日志记录器
pub struct TraceLogger {
    config: TraceLoggerConfig,
    /// 内存缓存
    cache: RwLock<HashMap<String, TraceContext>>,
    /// 数据库（可选）
    db: Option<Arc<Database>>,
}

impl TraceLogger {
    pub fn new() -> Self {
        Self {
            config: TraceLoggerConfig::default(),
            cache: RwLock::new(HashMap::new()),
            db: None,
        }
    }

    pub fn with_config(config: TraceLoggerConfig) -> Self {
        Self {
            config,
            cache: RwLock::new(HashMap::new()),
            db: None,
        }
    }

    pub fn with_db(mut self, db: Arc<Database>) -> Self {
        self.db = Some(db);
        self
    }

    /// 开始新的 Trace
    pub async fn start_trace(&self, session_id: &str) -> TraceContext {
        let ctx = TraceContext::new(session_id);
        
        if self.should_sample() {
            let mut cache = self.cache.write().await;
            cache.insert(ctx.trace_id.clone(), ctx.clone());
            self.cleanup_cache_if_needed(&mut cache);
        }

        ctx
    }

    /// 更新 Trace
    pub async fn update_trace(&self, ctx: &TraceContext) {
        if !self.config.enabled {
            return;
        }

        let mut cache = self.cache.write().await;
        cache.insert(ctx.trace_id.clone(), ctx.clone());
    }

    /// 完成并保存 Trace
    pub async fn finish_trace(&self, ctx: &mut TraceContext) -> AppResult<()> {
        ctx.finish();

        if !self.config.enabled {
            return Ok(());
        }

        // 更新缓存
        {
            let mut cache = self.cache.write().await;
            cache.insert(ctx.trace_id.clone(), ctx.clone());
        }

        // 持久化
        if self.config.persist_to_db {
            self.persist_trace(ctx).await?;
        }

        // 打印日志
        tracing::debug!("Trace completed: {}", serde_json::to_string(&ctx.to_log_json()).unwrap_or_default());

        Ok(())
    }

    /// 获取 Trace
    pub async fn get_trace(&self, trace_id: &str) -> Option<TraceContext> {
        let cache = self.cache.read().await;
        cache.get(trace_id).cloned()
    }

    /// 按 Session 获取最近的 Traces
    pub async fn get_session_traces(&self, session_id: &str, limit: usize) -> Vec<TraceContext> {
        let cache = self.cache.read().await;
        let mut traces: Vec<_> = cache
            .values()
            .filter(|t| t.session_id == session_id)
            .cloned()
            .collect();
        
        traces.sort_by_key(|t| std::cmp::Reverse(t.start_time));
        traces.truncate(limit);
        traces
    }

    /// 查询 Traces
    pub async fn query_traces(&self, query: &TraceQuery) -> Vec<TraceSummary> {
        let cache = self.cache.read().await;
        
        cache
            .values()
            .filter(|t| {
                // 时间范围过滤
                if let Some(start) = query.start_time {
                    if t.start_time < start {
                        return false;
                    }
                }
                if let Some(end) = query.end_time {
                    if t.start_time > end {
                        return false;
                    }
                }
                // Session 过滤
                if let Some(ref sid) = query.session_id {
                    if &t.session_id != sid {
                        return false;
                    }
                }
                true
            })
            .take(query.limit.unwrap_or(100))
            .map(|t| TraceSummary::from(t))
            .collect()
    }

    /// 健康统计
    pub async fn stats(&self) -> TraceStats {
        let cache = self.cache.read().await;
        
        let total = cache.len();
        let completed = cache.values().filter(|t| t.end_time.is_some()).count();
        let avg_duration = if completed > 0 {
            let sum: i64 = cache
                .values()
                .filter_map(|t| t.duration_ms())
                .sum();
            sum / completed as i64
        } else {
            0
        };

        TraceStats {
            total_traces: total,
            completed_traces: completed,
            active_traces: total - completed,
            avg_duration_ms: avg_duration,
        }
    }

    // ========================================================================
    // 私有方法
    // ========================================================================

    fn should_sample(&self) -> bool {
        if !self.config.enabled {
            return false;
        }
        if self.config.sample_rate >= 1.0 {
            return true;
        }
        rand::random::<f64>() < self.config.sample_rate
    }

    fn cleanup_cache_if_needed(&self, cache: &mut HashMap<String, TraceContext>) {
        if cache.len() > self.config.max_cache_size {
            // 移除最旧的 20%
            let to_remove = cache.len() / 5;
            let mut entries: Vec<_> = cache.iter().map(|(k, v)| (k.clone(), v.start_time)).collect();
            entries.sort_by_key(|(_, time)| *time);
            
            for (key, _) in entries.into_iter().take(to_remove) {
                cache.remove(&key);
            }
        }
    }

    async fn persist_trace(&self, ctx: &TraceContext) -> AppResult<()> {
        if let Some(db) = &self.db {
            let conn = db.get_conn()?;
            
            let trace_json = serde_json::to_string(&ctx.to_log_json())
                .unwrap_or_default();

            conn.execute(
                r#"
                INSERT OR REPLACE INTO traces (trace_id, session_id, data, start_time, end_time)
                VALUES (?, ?, ?, ?, ?)
                "#,
                rusqlite::params![
                    ctx.trace_id,
                    ctx.session_id,
                    trace_json,
                    ctx.start_time,
                    ctx.end_time,
                ],
            )?;
        }

        Ok(())
    }
}

impl Default for TraceLogger {
    fn default() -> Self {
        Self::new()
    }
}

/// Trace 查询
#[derive(Debug, Clone, Deserialize)]
pub struct TraceQuery {
    pub session_id: Option<String>,
    pub start_time: Option<i64>,
    pub end_time: Option<i64>,
    pub limit: Option<usize>,
}

/// Trace 摘要
#[derive(Debug, Clone, Serialize)]
pub struct TraceSummary {
    pub trace_id: String,
    pub session_id: String,
    pub start_time: i64,
    pub end_time: Option<i64>,
    pub duration_ms: Option<i64>,
    pub event_count: usize,
}

impl From<&TraceContext> for TraceSummary {
    fn from(ctx: &TraceContext) -> Self {
        Self {
            trace_id: ctx.trace_id.clone(),
            session_id: ctx.session_id.clone(),
            start_time: ctx.start_time,
            end_time: ctx.end_time,
            duration_ms: ctx.duration_ms(),
            event_count: ctx.events.len(),
        }
    }
}

/// Trace 统计
#[derive(Debug, Clone, Serialize)]
pub struct TraceStats {
    pub total_traces: usize,
    pub completed_traces: usize,
    pub active_traces: usize,
    pub avg_duration_ms: i64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_start_trace() {
        let logger = TraceLogger::new();
        let ctx = logger.start_trace("session_1").await;

        assert!(!ctx.trace_id.is_empty());
        assert_eq!(ctx.session_id, "session_1");
    }

    #[tokio::test]
    async fn test_get_trace() {
        let logger = TraceLogger::new();
        let ctx = logger.start_trace("session_1").await;
        let trace_id = ctx.trace_id.clone();

        let retrieved = logger.get_trace(&trace_id).await;
        assert!(retrieved.is_some());
        assert_eq!(retrieved.unwrap().trace_id, trace_id);
    }

    #[tokio::test]
    async fn test_finish_trace() {
        let logger = TraceLogger::new();
        let mut ctx = logger.start_trace("session_1").await;
        ctx.record_user_input("test");

        logger.finish_trace(&mut ctx).await.unwrap();

        assert!(ctx.end_time.is_some());
    }

    #[tokio::test]
    async fn test_stats() {
        let logger = TraceLogger::new();
        
        let mut ctx1 = logger.start_trace("session_1").await;
        logger.finish_trace(&mut ctx1).await.unwrap();
        
        let _ctx2 = logger.start_trace("session_1").await;

        let stats = logger.stats().await;
        assert_eq!(stats.total_traces, 2);
        assert_eq!(stats.completed_traces, 1);
        assert_eq!(stats.active_traces, 1);
    }
}


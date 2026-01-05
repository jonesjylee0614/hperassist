//! HTTP API 服务器 - 统一的前后端通信入口
//!
//! ## 架构说明
//!
//! HyperAssist 采用 **HTTP API 统一架构**：
//! - Tauri 桌面应用和浏览器都通过 HTTP API (localhost:3721) 与后端通信
//! - 不使用 Tauri invoke (IPC)，简化代码维护
//!
//! ## 优点
//!
//! 1. 代码统一：前端只需维护一套 API 调用逻辑
//! 2. 调试方便：可用 Postman、curl 等工具测试
//! 3. 热更新即时生效：前端修改无需重启后端
//! 4. 符合现代趋势：Notion、Slack 等应用都采用类似架构
//!
//! ## 端口
//!
//! HTTP API 运行在 `http://127.0.0.1:3721`

use axum::{
    extract::{State, Path},
    http::{Method, StatusCode},
    routing::{get, post},
    Json, Router,
};
use tower_http::cors::{Any, CorsLayer};
use std::sync::Arc;
use crate::db::Database;
use crate::db::models::entry::*;
use crate::db::models::task::*;
use crate::db::repository::{EntryRepository, TaskRepository};
use crate::llm::cloud::bailian::{BailianClient, BailianModel, Message as BailianMessage, get_api_key_from_env};
use crate::job::{JobManager, Job, JobStatus, SubmitJobRequest, SubmitJobResponse};
use crate::intent::{IntentRouter, ExecutionResult};
use crate::llm::router::{ModelRouter, ModelTierInfo, ComplexityAssessment};
use crate::config::{ModelTier, ModelTierConfig};
use crate::commands::agent::AgentToolInfo;
use crate::skill::{SkillRouter, RouteDecision, SkillRegistry};
use crate::skill::registry::create_shared_registry;
use crate::session::{SessionManager, ListContext, ListItem, ListMeta, ContextualAction};
use crate::skill::types::FormAction;
use crate::api::fsm_routes::fsm_routes;
use crate::conversation::Orchestrator;
use crate::effects::EffectsManager;
use crate::flow::FlowManager;
use crate::workspace::WorkspaceState;
use crate::trace::TraceLogger;
use tokio::sync::RwLock;

/// HTTP API 应用状态
pub struct ApiState {
    pub db: Arc<Database>,
    pub job_manager: Arc<JobManager>,
    pub skill_registry: Arc<RwLock<SkillRegistry>>,
    pub skill_router: Arc<SkillRouter>,
    pub session_manager: Arc<SessionManager>,
    pub orchestrator: Arc<Orchestrator>,
    /// Effects 管理器 - 副作用执行和回滚
    pub effects_manager: Arc<EffectsManager>,
    /// Flow 管理器 - 对话流程状态管理
    pub flow_manager: Arc<FlowManager>,
    /// Workspace 状态 - 统一数据访问层
    pub workspace_state: Arc<WorkspaceState>,
    /// Trace 日志记录器 - 可观测性追踪
    pub trace_logger: Arc<TraceLogger>,
    /// P2-2: TaskService - 任务统一抽象层
    pub task_service: Arc<crate::services::TaskService>,
    /// P2-2: SkillExecutor - 集成 EffectsManager 的执行器
    pub skill_executor: Arc<RwLock<crate::skill::executor::SkillExecutor>>,
}

/// 创建 HTTP API 路由
pub fn create_router(db: Arc<Database>, job_manager: Arc<JobManager>) -> Router {
    // 创建 SkillRegistry 和 SkillRouter
    let skill_registry = create_shared_registry();
    let skill_router = Arc::new(SkillRouter::new(skill_registry.clone()));
    // 创建 SessionManager
    let session_manager = Arc::new(SessionManager::with_db(db.clone()));
    
    // 创建 FSM 相关管理器
    let workspace_state = Arc::new(WorkspaceState::new(db.clone()));
    let effects_manager = Arc::new(
        EffectsManager::new()
            .with_workspace(workspace_state.clone())
    );
    let flow_manager = Arc::new(FlowManager::new().with_db(db.clone()));
    let trace_logger = Arc::new(TraceLogger::new().with_db(db.clone()));
    
    // 创建 Orchestrator (FSM 中控) - 传入管理器
    let orchestrator = Arc::new(Orchestrator::with_managers(
        session_manager.clone(),
        effects_manager.clone(),
        flow_manager.clone(),
    ));

    // P2-2: 创建 TaskService 和 SkillExecutor
    let task_service = Arc::new(crate::services::TaskService::new(db.clone()));
    let skill_executor = Arc::new(RwLock::new(
        crate::skill::executor::SkillExecutor::new(skill_registry.clone())
            .with_effects_manager(effects_manager.clone())
            .with_task_service(task_service.clone())
            .with_database(db.clone())  // Phase 1: 添加数据库连接
    ));

    let state = Arc::new(ApiState {
        db,
        job_manager,
        skill_registry,
        skill_router,
        session_manager,
        orchestrator,
        effects_manager,
        flow_manager,
        workspace_state,
        trace_logger,
        task_service,
        skill_executor,
    });
    
    // CORS 配置 - 允许本地开发
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods([Method::GET, Method::POST, Method::PUT, Method::DELETE, Method::OPTIONS])
        .allow_headers(Any);
    
    Router::new()
        // Entry 路由
        .route("/api/entries", get(list_entries_get).post(list_entries))
        .route("/api/entries/create", post(create_entry))
        .route("/api/entries/:id", get(get_entry).put(update_entry).delete(delete_entry_handler))
        // Task 路由
        .route("/api/tasks", get(list_tasks_get).post(list_tasks))
        .route("/api/tasks/create", post(create_task))
        .route("/api/tasks/:id", get(get_task).put(update_task).delete(delete_task_handler))
        .route("/api/tasks/today", get(get_today_schedule))
        // Settings 路由
        .route("/api/settings", get(get_settings).post(save_settings))
        // Search 路由
        .route("/api/search", post(search))
        // Insights 路由
        .route("/api/insights", get(get_insights))
        // LLM 路由 (旧 API，保持兼容)
        .route("/api/llm/chat", post(chat_with_llm))
        .route("/api/llm/availability", get(check_llm_availability))
        // Job 路由 (新异步 Job 系统)
        .route("/api/jobs", get(list_jobs).post(submit_job))
        .route("/api/jobs/:id", get(get_job))
        .route("/api/jobs/:id/cancel", post(cancel_job))
        .route("/api/jobs/:id/wait", post(wait_for_job))
        .route("/api/jobs/stats", get(get_job_stats))
        // AI 路由 (AI OS 模式) - 统一使用 v2
        .route("/api/ai/chat", post(ai_chat_v2))       // 主入口（兼容旧路径）
        .route("/api/ai/chat/v2", post(ai_chat_v2))    // 基于 SkillRouter
        .route("/api/ai/suggestions", get(ai_suggestions))
        // Agent 路由 (模型配置、工具列表)
        .route("/api/agent/tools", get(get_agent_tools))
        .route("/api/agent/model-tiers", get(get_model_tiers))
        .route("/api/agent/model-config", get(get_model_config).post(update_model_config))
        .route("/api/agent/assess-complexity", post(assess_task_complexity))
        .route("/api/agent/recommend-model", post(get_recommended_model))
        // Skill 路由 (新一代 AI OS Skill 系统)
        .route("/api/skills", get(list_skills))
        .route("/api/skills/recognize", post(recognize_skill))
        .route("/api/skills/execute", post(execute_skill))
        .route("/api/skills/run", post(recognize_and_execute))
        .route("/api/skills/stats", get(skill_stats))
        .route("/api/skills/:id", get(get_skill_detail))
        // 健康检查
        .route("/api/health", get(health_check))
        // Trace 日志路由
        .route("/api/traces/session/:session_id", get(get_session_traces))
        .route("/api/traces/:trace_id", get(get_trace_detail))
        // FSM 路由 (对话状态机)
        .nest("/api/fsm", fsm_routes())
        .with_state(state)
        .layer(cors)
}

/// 启动 HTTP 服务器
pub async fn start_server(db: Arc<Database>, job_manager: Arc<JobManager>, port: u16) {
    let app = create_router(db, job_manager);
    let listener = tokio::net::TcpListener::bind(format!("127.0.0.1:{}", port))
        .await
        .expect("Failed to bind HTTP server");
    
    tracing::info!("HTTP API server running on http://127.0.0.1:{}", port);
    
    axum::serve(listener, app)
        .await
        .expect("HTTP server error");
}

// ==================== Entry 处理函数 ====================

async fn list_entries_get(
    State(state): State<Arc<ApiState>>,
) -> Result<Json<EntryListResponse>, (StatusCode, String)> {
    let conn = state.db.get_conn().map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    let result = EntryRepository::list(&conn, &EntryListQuery::default()).map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(Json(result))
}

async fn list_entries(
    State(state): State<Arc<ApiState>>,
    Json(query): Json<EntryListQuery>,
) -> Result<Json<EntryListResponse>, (StatusCode, String)> {
    let conn = state.db.get_conn().map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    let result = EntryRepository::list(&conn, &query).map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(Json(result))
}

async fn get_entry(
    State(state): State<Arc<ApiState>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<Entry>, (StatusCode, String)> {
    let conn = state.db.get_conn().map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    let result = EntryRepository::get(&conn, &id).map_err(|e| (StatusCode::NOT_FOUND, e.to_string()))?;
    Ok(Json(result))
}

async fn create_entry(
    State(state): State<Arc<ApiState>>,
    Json(request): Json<CreateEntryRequest>,
) -> Result<Json<Entry>, (StatusCode, String)> {
    let conn = state.db.get_conn().map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    let now = chrono::Utc::now().timestamp_millis();
    let id = uuid::Uuid::new_v4().to_string();
    
    let entry = Entry {
        id: id.clone(),
        content: request.content.clone(),
        security_level: request.security_level,
        entry_type: request.entry_type.unwrap_or_else(|| "unknown".to_string()),
        status: "active".to_string(),
        created_at: now,
        updated_at: now,
        deleted_at: None,
        version: 1,
    };

    let content_cipher = request.content.as_bytes();
    EntryRepository::create(&conn, &entry, content_cipher).map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    Ok(Json(entry))
}

async fn update_entry(
    State(state): State<Arc<ApiState>>,
    axum::extract::Path(id): axum::extract::Path<String>,
    Json(request): Json<UpdateEntryRequest>,
) -> Result<Json<Entry>, (StatusCode, String)> {
    let conn = state.db.get_conn().map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    let mut entry = EntryRepository::get(&conn, &id).map_err(|e| (StatusCode::NOT_FOUND, e.to_string()))?;
    let now = chrono::Utc::now().timestamp_millis();

    if let Some(content) = &request.content {
        entry.content = content.clone();
    }
    if let Some(security_level) = request.security_level {
        entry.security_level = security_level;
    }
    if let Some(entry_type) = &request.entry_type {
        entry.entry_type = entry_type.clone();
    }
    if let Some(status) = &request.status {
        entry.status = status.clone();
    }
    entry.updated_at = now;

    let content_cipher = request.content.as_ref().map(|c| c.as_bytes());
    EntryRepository::update(&conn, &entry, content_cipher).map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    Ok(Json(entry))
}

async fn delete_entry_handler(
    State(state): State<Arc<ApiState>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<StatusCode, (StatusCode, String)> {
    let conn = state.db.get_conn().map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    EntryRepository::delete(&conn, &id).map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(StatusCode::NO_CONTENT)
}

// ==================== Task 处理函数 ====================

async fn list_tasks_get(
    State(state): State<Arc<ApiState>>,
) -> Result<Json<Vec<Task>>, (StatusCode, String)> {
    let conn = state.db.get_conn().map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    let result = TaskRepository::list(&conn, &TaskListQuery::default()).map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(Json(result))
}

async fn list_tasks(
    State(state): State<Arc<ApiState>>,
    Json(query): Json<TaskListQuery>,
) -> Result<Json<Vec<Task>>, (StatusCode, String)> {
    let conn = state.db.get_conn().map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    let result = TaskRepository::list(&conn, &query).map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(Json(result))
}

async fn get_task(
    State(state): State<Arc<ApiState>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<Task>, (StatusCode, String)> {
    let conn = state.db.get_conn().map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    let result = TaskRepository::get(&conn, &id).map_err(|e| (StatusCode::NOT_FOUND, e.to_string()))?;
    Ok(Json(result))
}

async fn create_task(
    State(state): State<Arc<ApiState>>,
    Json(request): Json<CreateTaskRequest>,
) -> Result<Json<Task>, (StatusCode, String)> {
    let conn = state.db.get_conn().map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    let now = chrono::Utc::now().timestamp_millis();
    let id = uuid::Uuid::new_v4().to_string();
    
    let task = Task {
        id: id.clone(),
        entry_id: request.entry_id.clone(),
        title: request.title.clone(),
        description: request.description.clone(),
        status: "pending".to_string(),
        priority: request.priority.unwrap_or(0),
        due_date: request.due_date,
        completed_at: None,
        security_level: request.security_level.unwrap_or(1),
        tags: request.tags.clone().unwrap_or_default(),
        created_at: now,
        updated_at: now,
    };

    let title_cipher = request.title.as_bytes();
    let desc_cipher = request.description.as_ref().map(|d| d.as_bytes());
    TaskRepository::create(&conn, &task, title_cipher, desc_cipher).map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    Ok(Json(task))
}

async fn update_task(
    State(state): State<Arc<ApiState>>,
    axum::extract::Path(id): axum::extract::Path<String>,
    Json(request): Json<UpdateTaskRequest>,
) -> Result<Json<Task>, (StatusCode, String)> {
    let conn = state.db.get_conn().map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    let mut task = TaskRepository::get(&conn, &id).map_err(|e| (StatusCode::NOT_FOUND, e.to_string()))?;
    let now = chrono::Utc::now().timestamp_millis();

    if let Some(status) = &request.status {
        task.status = status.clone();
        if status == "completed" && task.completed_at.is_none() {
            task.completed_at = Some(now);
        }
    }
    if let Some(priority) = request.priority {
        task.priority = priority;
    }
    if let Some(due_date) = request.due_date {
        task.due_date = Some(due_date);
    }
    if let Some(tags) = &request.tags {
        task.tags = tags.clone();
    }
    task.updated_at = now;

    TaskRepository::update(&conn, &task).map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    Ok(Json(task))
}

async fn delete_task_handler(
    State(state): State<Arc<ApiState>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<StatusCode, (StatusCode, String)> {
    let conn = state.db.get_conn().map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    TaskRepository::delete(&conn, &id).map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(StatusCode::NO_CONTENT)
}

// ==================== Settings 处理函数 ====================

#[derive(serde::Deserialize)]
struct SettingsRequest {
    settings: serde_json::Value,
}

async fn get_settings(
    State(state): State<Arc<ApiState>>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let conn = state.db.get_conn().map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    
    // 从 settings 表读取所有设置
    let mut settings = serde_json::Map::new();
    let mut stmt = conn.prepare("SELECT key, value FROM settings").map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    let rows = stmt.query_map([], |row| {
        let key: String = row.get(0)?;
        let value: String = row.get(1)?;
        Ok((key, value))
    }).map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    
    for row in rows {
        if let Ok((key, value)) = row {
            if let Ok(json_value) = serde_json::from_str(&value) {
                settings.insert(key, json_value);
            } else {
                settings.insert(key, serde_json::Value::String(value));
            }
        }
    }
    
    Ok(Json(serde_json::Value::Object(settings)))
}

async fn save_settings(
    State(state): State<Arc<ApiState>>,
    Json(request): Json<SettingsRequest>,
) -> Result<StatusCode, (StatusCode, String)> {
    let conn = state.db.get_conn().map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    let now = chrono::Utc::now().timestamp_millis();
    
    if let Some(obj) = request.settings.as_object() {
        for (key, value) in obj {
            let value_str = serde_json::to_string(value).unwrap_or_default();
            conn.execute(
                "INSERT OR REPLACE INTO settings (key, value, updated_at) VALUES (?, ?, ?)",
                rusqlite::params![key, value_str, now],
            ).map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
        }
    }
    
    Ok(StatusCode::OK)
}

// ==================== Search 处理函数 ====================

#[derive(serde::Deserialize)]
struct SearchRequest {
    query: String,
    #[serde(rename = "type")]
    search_type: Option<String>,
    page: Option<i32>,
    #[serde(rename = "pageSize")]
    page_size: Option<i32>,
}

#[derive(serde::Serialize)]
struct SearchResult {
    id: String,
    #[serde(rename = "type")]
    result_type: String,
    title: String,
    snippet: String,
    score: f64,
    #[serde(rename = "createdAt")]
    created_at: i64,
}

#[derive(serde::Serialize)]
struct SearchResponse {
    results: Vec<SearchResult>,
    total: i64,
    took: i64,
    query: String,
}

async fn search(
    State(state): State<Arc<ApiState>>,
    Json(request): Json<SearchRequest>,
) -> Result<Json<SearchResponse>, (StatusCode, String)> {
    let conn = state.db.get_conn().map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    let page_size = request.page_size.unwrap_or(50);
    
    // 搜索 entries
    let entry_query = EntryListQuery {
        page: Some(1),
        page_size: Some(page_size),
        keyword: Some(request.query.clone()),
        ..Default::default()
    };
    
    let entries = EntryRepository::list(&conn, &entry_query).map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    
    let results: Vec<SearchResult> = entries.entries.into_iter().map(|e| {
        SearchResult {
            id: e.id,
            result_type: "entry".to_string(),
            title: e.content.chars().take(50).collect(),
            snippet: e.content,
            score: 0.8,
            created_at: e.created_at,
        }
    }).collect();
    
    Ok(Json(SearchResponse {
        total: entries.total,
        results,
        took: 50,
        query: request.query,
    }))
}

// ==================== Today Schedule 处理函数 ====================

#[derive(serde::Serialize)]
struct TodayScheduleItem {
    task: Task,
    #[serde(rename = "suggestedTime")]
    suggested_time: Option<String>,
    #[serde(rename = "energyRequired")]
    energy_required: String,
    reason: String,
}

#[derive(serde::Serialize)]
struct TodayScheduleResponse {
    items: Vec<TodayScheduleItem>,
    #[serde(rename = "completedToday")]
    completed_today: i32,
    #[serde(rename = "totalToday")]
    total_today: i32,
    insights: Vec<String>,
}

async fn get_today_schedule(
    State(state): State<Arc<ApiState>>,
) -> Result<Json<TodayScheduleResponse>, (StatusCode, String)> {
    let conn = state.db.get_conn().map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    
    let query = TaskListQuery {
        status: Some("pending".to_string()),
        ..Default::default()
    };
    
    let tasks = TaskRepository::list(&conn, &query).map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    
    let items: Vec<TodayScheduleItem> = tasks.into_iter().map(|task| {
        TodayScheduleItem {
            task,
            suggested_time: None,
            energy_required: "medium".to_string(),
            reason: "基于优先级排序".to_string(),
        }
    }).collect();
    
    Ok(Json(TodayScheduleResponse {
        items,
        completed_today: 0,
        total_today: 0,
        insights: vec![
            "今天有待处理的任务".to_string(),
            "建议在上午处理高优先级任务".to_string(),
        ],
    }))
}

// ==================== Insights 处理函数 ====================

#[derive(serde::Serialize)]
struct InsightsResponse {
    #[serde(rename = "weeklyStats")]
    weekly_stats: WeeklyStats,
    patterns: Vec<Pattern>,
    suggestions: Vec<String>,
}

#[derive(serde::Serialize)]
struct WeeklyStats {
    #[serde(rename = "totalEntries")]
    total_entries: i64,
    #[serde(rename = "totalTasks")]
    total_tasks: i64,
    #[serde(rename = "completedTasks")]
    completed_tasks: i64,
    #[serde(rename = "avgEntriesPerDay")]
    avg_entries_per_day: f64,
}

#[derive(serde::Serialize)]
struct Pattern {
    #[serde(rename = "type")]
    pattern_type: String,
    description: String,
}

async fn get_insights(
    State(state): State<Arc<ApiState>>,
) -> Result<Json<InsightsResponse>, (StatusCode, String)> {
    let conn = state.db.get_conn().map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    
    // 获取统计数据
    let total_entries: i64 = conn.query_row(
        "SELECT COUNT(*) FROM entries WHERE status != 'deleted'",
        [],
        |row| row.get(0),
    ).unwrap_or(0);
    
    let total_tasks: i64 = conn.query_row(
        "SELECT COUNT(*) FROM tasks",
        [],
        |row| row.get(0),
    ).unwrap_or(0);
    
    let completed_tasks: i64 = conn.query_row(
        "SELECT COUNT(*) FROM tasks WHERE status = 'completed'",
        [],
        |row| row.get(0),
    ).unwrap_or(0);
    
    Ok(Json(InsightsResponse {
        weekly_stats: WeeklyStats {
            total_entries,
            total_tasks,
            completed_tasks,
            avg_entries_per_day: total_entries as f64 / 7.0,
        },
        patterns: vec![
            Pattern {
                pattern_type: "productivity".to_string(),
                description: "根据你的使用模式，上午效率最高".to_string(),
            },
        ],
        suggestions: vec![
            "建议定期回顾和整理你的想法".to_string(),
            "可以尝试将大任务拆分成小任务".to_string(),
        ],
    }))
}

// ==================== LLM 处理函数 ====================

#[derive(serde::Deserialize)]
struct LLMChatRequest {
    prompt: String,
    context: Option<Vec<String>>,
    #[serde(rename = "maxTokens")]
    max_tokens: Option<i32>,
    temperature: Option<f32>,
    provider: Option<String>,
    model: Option<String>,
}

#[derive(serde::Serialize)]
struct LLMChatResponse {
    content: String,
    model: String,
    provider: String,
    #[serde(rename = "tokensUsed")]
    tokens_used: TokensUsed,
    #[serde(rename = "finishReason")]
    finish_reason: String,
}

#[derive(serde::Serialize)]
struct TokensUsed {
    prompt: i32,
    completion: i32,
    total: i32,
}

#[derive(serde::Serialize)]
struct LLMAvailabilityResponse {
    #[serde(rename = "localAvailable")]
    local_available: bool,
    #[serde(rename = "cloudAvailable")]
    cloud_available: bool,
    #[serde(rename = "bailianAvailable")]
    bailian_available: bool,
    #[serde(rename = "localModels")]
    local_models: Vec<String>,
    #[serde(rename = "bailianModels")]
    bailian_models: Vec<String>,
}

async fn chat_with_llm(
    Json(request): Json<LLMChatRequest>,
) -> Result<Json<LLMChatResponse>, (StatusCode, String)> {
    // 从环境变量获取 API Key
    let api_key = get_api_key_from_env()
        .ok_or_else(|| (StatusCode::SERVICE_UNAVAILABLE, "未设置 BAILIAN_API_KEY 环境变量".to_string()))?;
    
    let client = BailianClient::new(&api_key);
    
    // 构建消息
    let mut messages = Vec::new();
    
    // 添加系统消息（如果有上下文）
    if let Some(context) = &request.context {
        if !context.is_empty() {
            let system_content = format!(
                "以下是相关的上下文信息:\n\n{}\n\n请根据这些信息回答用户的问题。",
                context.join("\n\n")
            );
            messages.push(BailianMessage {
                role: "system".to_string(),
                content: system_content,
            });
        }
    }
    
    // 添加用户消息
    messages.push(BailianMessage {
        role: "user".to_string(),
        content: request.prompt.clone(),
    });
    
    // 使用指定的模型或默认模型 (qwen-max)
    let model = request.model.as_deref().unwrap_or("qwen-max");
    let temperature = request.temperature.unwrap_or(0.7);
    let max_tokens = request.max_tokens;
    
    tracing::info!("HTTP API: Calling Bailian LLM with model: {}", model);
    
    match client.chat(model, messages, temperature, max_tokens).await {
        Ok((content, usage)) => {
            Ok(Json(LLMChatResponse {
                content,
                model: model.to_string(),
                provider: "bailian".to_string(),
                tokens_used: TokensUsed {
                    prompt: usage.prompt_tokens,
                    completion: usage.completion_tokens,
                    total: usage.total_tokens,
                },
                finish_reason: "stop".to_string(),
            }))
        }
        Err(e) => {
            tracing::error!("Bailian LLM call failed: {}", e);
            Err((StatusCode::INTERNAL_SERVER_ERROR, format!("LLM 调用失败: {}", e)))
        }
    }
}

async fn check_llm_availability() -> Json<LLMAvailabilityResponse> {
    // 检查 Ollama
    let local_available = reqwest::Client::new()
        .get("http://localhost:11434/api/tags")
        .send()
        .await
        .map(|r| r.status().is_success())
        .unwrap_or(false);

    let local_models = if local_available {
        vec!["qwen2.5:7b".to_string(), "llama3.2:3b".to_string()]
    } else {
        vec![]
    };

    // 检查百炼 API Key 是否设置
    let bailian_available = get_api_key_from_env().is_some();
    
    // 百炼可用模型列表
    let bailian_models = if bailian_available {
        BailianModel::all()
            .iter()
            .map(|m| m.as_str().to_string())
            .collect()
    } else {
        vec![]
    };

    Json(LLMAvailabilityResponse {
        local_available,
        cloud_available: false,
        bailian_available,
        local_models,
        bailian_models,
    })
}

// ==================== Job 处理函数 ====================

/// 提交 Job
async fn submit_job(
    State(state): State<Arc<ApiState>>,
    Json(request): Json<SubmitJobRequest>,
) -> Result<Json<SubmitJobResponse>, (StatusCode, String)> {
    let job_id = state.job_manager.submit(request.job_type, request.priority).await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    
    Ok(Json(SubmitJobResponse {
        job_id,
        status: JobStatus::Queued,
    }))
}

/// 获取 Job 列表
async fn list_jobs(
    State(state): State<Arc<ApiState>>,
) -> Json<Vec<Job>> {
    Json(state.job_manager.get_all_jobs())
}

/// 获取单个 Job
async fn get_job(
    State(state): State<Arc<ApiState>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<Job>, (StatusCode, String)> {
    state.job_manager.get_job(&id)
        .map(Json)
        .ok_or_else(|| (StatusCode::NOT_FOUND, "Job not found".to_string()))
}

/// 取消 Job
async fn cancel_job(
    State(state): State<Arc<ApiState>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<StatusCode, (StatusCode, String)> {
    state.job_manager.cancel(&id).await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(StatusCode::OK)
}

/// 等待 Job 完成
#[derive(serde::Deserialize)]
struct WaitForJobRequest {
    timeout_secs: Option<u64>,
}

async fn wait_for_job(
    State(state): State<Arc<ApiState>>,
    axum::extract::Path(id): axum::extract::Path<String>,
    Json(request): Json<WaitForJobRequest>,
) -> Result<Json<Job>, (StatusCode, String)> {
    state.job_manager.wait_for(&id, request.timeout_secs.unwrap_or(120)).await
        .map(Json)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))
}

/// 获取 Job 统计
async fn get_job_stats(
    State(state): State<Arc<ApiState>>,
) -> Json<crate::job::JobStoreStats> {
    Json(state.job_manager.stats())
}

// ==================== AI 处理函数 (AI OS 模式) ====================
// 统一使用 v2 架构：SkillRouter + SkillExecutor

/// AI 对话入口 V2 - 基于 SkillRouter 的新架构
/// 
/// 特点：
/// - 使用 SkillRegistry 进行技能路由
/// - 支持两阶段路由：候选检索 + LLM 精排
/// - 副作用门控，防止误操作
/// - 会话管理，支持多轮对话
#[derive(serde::Deserialize)]
struct AIChatV2Request {
    input: String,
    #[serde(rename = "useLlm")]
    use_llm: Option<bool>,
    /// 会话 ID（可选，不传则创建新会话）
    #[serde(rename = "sessionId")]
    session_id: Option<String>,
}

#[derive(serde::Serialize)]
#[derive(Default)]
struct AIChatV2Response {
    success: bool,
    #[serde(default)]
    message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    data: Option<serde_json::Value>,
    #[serde(default)]
    suggestions: Vec<String>,
    #[serde(default)]
    decision: serde_json::Value,
    #[serde(default)]
    processing_time_ms: u64,
    /// 会话 ID
    #[serde(rename = "sessionId", default)]
    session_id: String,
    /// Trace ID（用于追踪完整日志链）
    #[serde(rename = "traceId", default, skip_serializing_if = "Option::is_none")]
    trace_id: Option<String>,
    /// 列表元数据（用于分页和选择）
    #[serde(rename = "listMeta", default, skip_serializing_if = "Option::is_none")]
    list_meta: Option<ListMeta>,
    /// 表单动作（用于触发显示表单）
    #[serde(rename = "formAction", default, skip_serializing_if = "Option::is_none")]
    form_action: Option<FormAction>,
}

#[axum::debug_handler]
async fn ai_chat_v2(
    State(state): State<Arc<ApiState>>,
    Json(request): Json<AIChatV2Request>,
) -> Json<AIChatV2Response> {
    let start = std::time::Instant::now();
    let use_llm = request.use_llm.unwrap_or(true);

    // 获取或创建会话
    let session = match state.session_manager.get_or_create(request.session_id.as_deref()).await {
        Ok(s) => s,
        Err(e) => {
            return Json(AIChatV2Response {
                success: false,
                message: format!("会话管理失败: {}", e),
                data: None,
                suggestions: vec![],
                decision: serde_json::json!({}),
                processing_time_ms: start.elapsed().as_millis() as u64,
                session_id: String::new(),
                trace_id: None,
                list_meta: None,
                form_action: None,
            });
        }
    };
    let session_id = session.id.clone();

    // 开始 Trace 日志记录
    let mut trace_ctx = state.trace_logger.start_trace(&session_id).await;
    let trace_id = trace_ctx.trace_id.clone();
    trace_ctx.record_user_input(&request.input);
    trace_ctx.add_metadata("use_llm", serde_json::json!(use_llm));

    // 添加用户消息到会话
    let _ = state.session_manager.add_user_message(&session_id, &request.input).await;

    // 首先检查是否是上下文感知意图（选择列表项、分页等）
    let contextual_action = state.session_manager
        .handle_contextual_intent(&session_id, &request.input)
        .await
        .unwrap_or(ContextualAction::None);

    // 如果是上下文意图，处理它
    if contextual_action.is_contextual() {
        // 完成 trace
        trace_ctx.add_event(crate::trace::TraceEvent::new(crate::trace::TraceEventType::Custom("ContextualAction".to_string()))
            .with_data("action", serde_json::json!(format!("{:?}", contextual_action))));
        trace_ctx.finish();
        let _ = state.trace_logger.finish_trace(&mut trace_ctx).await;
        
        let mut response = handle_contextual_action(&state, &session_id, contextual_action, start).await;
        response.trace_id = Some(trace_id);
        return response;
    }

    // ========== 新增：检查是否有待完成的意图 ==========
    // 如果用户之前说"创建任务"，系统要求补充内容，现在用户输入了内容
    // 则继续完成之前的意图，而不是重新进行路由
    if let Ok(Some(pending)) = state.session_manager.get_pending_intent(&session_id).await {
        trace_ctx.add_event(crate::trace::TraceEvent::new(crate::trace::TraceEventType::Custom("PendingIntent".to_string()))
            .with_data("skill_id", serde_json::json!(pending.skill_id.clone())));
        trace_ctx.finish();
        let _ = state.trace_logger.finish_trace(&mut trace_ctx).await;
        
        let mut response = handle_pending_intent(&state, &session_id, &request.input, pending, start).await;
        response.trace_id = Some(trace_id);
        return response;
    }

    // 使用 SkillRouter 进行路由
    let route_start = std::time::Instant::now();
    let route_result = if use_llm {
        state.skill_router.route(&request.input).await
    } else {
        state.skill_router.route_without_llm(&request.input).await
    };
    let route_duration = route_start.elapsed().as_millis() as u64;
    
    trace_ctx.add_event(crate::trace::TraceEvent::new(crate::trace::TraceEventType::IntentClassified)
        .with_data("use_llm", serde_json::json!(use_llm))
        .with_data("route_result", serde_json::json!(route_result.is_ok()))
        .with_duration(route_duration));

    match route_result {
        Ok(result) => {
            match &result.decision {
                RouteDecision::Execute { skill_id, arguments, .. } => {
                    // 记录执行开始
                    trace_ctx.add_event(crate::trace::TraceEvent::new(crate::trace::TraceEventType::Custom("SkillExecute".to_string()))
                        .with_data("skill_id", serde_json::json!(skill_id))
                        .with_data("arguments", arguments.clone()));
                    
                    // 执行技能
                    let exec_start = std::time::Instant::now();
                    let exec_result = execute_skill_v2_with_session(
                        &state,
                        &session_id,
                        skill_id,
                        arguments.clone(),
                    ).await;
                    let exec_duration = exec_start.elapsed().as_millis() as u64;

                    match exec_result {
                        Ok((exec, list_meta)) => {
                            // 记录执行成功
                            trace_ctx.add_event(crate::trace::TraceEvent::new(crate::trace::TraceEventType::EffectExecuted)
                                .with_data("success", serde_json::json!(true))
                                .with_data("message_preview", serde_json::json!(exec.message.chars().take(100).collect::<String>()))
                                .with_duration(exec_duration));
                            
                            // 添加助手消息
                            let _ = state.session_manager.add_assistant_message(
                                &session_id, 
                                &exec.message, 
                                Some(skill_id)
                            ).await;

                            // 检查是否需要返回表单动作
                            let form_action = get_form_actions_for_skill(skill_id, &exec.suggestions);
                            
                            // 完成 trace
                            trace_ctx.finish();
                            let _ = state.trace_logger.finish_trace(&mut trace_ctx).await;
                            
                            Json(AIChatV2Response {
                                success: true,
                                message: exec.message,
                                data: exec.data,
                                suggestions: exec.suggestions,
                                decision: serde_json::to_value(&result.decision).unwrap_or_default(),
                                processing_time_ms: result.processing_time_ms,
                                session_id,
                                trace_id: Some(trace_id),
                                list_meta,
                                form_action,
                            })
                        }
                        Err(e) => {
                            // 记录执行失败
                            trace_ctx.record_error(&e, Some("skill_execution"));
                            trace_ctx.finish();
                            let _ = state.trace_logger.finish_trace(&mut trace_ctx).await;
                            
                            Json(AIChatV2Response {
                                success: false,
                                message: format!("执行失败: {}", e),
                                data: None,
                                suggestions: vec![],
                                decision: serde_json::to_value(&result.decision).unwrap_or_default(),
                                processing_time_ms: result.processing_time_ms,
                                session_id,
                                trace_id: Some(trace_id),
                                list_meta: None,
                                form_action: None,
                            })
                        }
                    }
                }
                RouteDecision::Clarify { message, options, original_input } => {
                    // 需要澄清
                    let suggestions: Vec<String> = options
                        .iter()
                        .map(|o| o.example.clone())
                        .filter(|s| !s.is_empty())
                        .collect();

                    // 检查是否是参数缺失的情况（options 为空）
                    // 如果是，保存 pending_intent 以便下次用户输入时继续
                    if options.is_empty() {
                        // 从路由结果中获取技能 ID（使用最高分的候选）
                        if let Some(top_candidate) = &result.top_candidate {
                            // 获取技能的必填字段
                            let missing_fields = get_skill_required_fields(&state, &top_candidate.skill_id).await;
                            if !missing_fields.is_empty() {
                                let pending = crate::session::PendingIntent::new(
                                    &top_candidate.skill_id,
                                    missing_fields,
                                    original_input,
                                );
                                let _ = state.session_manager.set_pending_intent(&session_id, pending).await;
                                tracing::info!(
                                    "Saved pending_intent for skill: {}, session: {}",
                                    top_candidate.skill_id,
                                    session_id
                                );
                            }
                        }
                    }

                    // 添加助手消息
                    let _ = state.session_manager.add_assistant_message(&session_id, message, None).await;

                    // 记录需要澄清
                    trace_ctx.add_event(crate::trace::TraceEvent::new(crate::trace::TraceEventType::ClarificationSent)
                        .with_data("options_count", serde_json::json!(options.len())));
                    trace_ctx.finish();
                    let _ = state.trace_logger.finish_trace(&mut trace_ctx).await;

                    Json(AIChatV2Response {
                        success: true,
                        message: message.clone(),
                        data: Some(serde_json::json!({
                            "type": "clarify",
                            "options": options,
                        })),
                        suggestions,
                        decision: serde_json::to_value(&result.decision).unwrap_or_default(),
                        processing_time_ms: result.processing_time_ms,
                        session_id,
                        trace_id: Some(trace_id.clone()),
                        list_meta: None,
                        form_action: None,
                    })
                }
                RouteDecision::Chat { message } => {
                    // 普通对话 - 调用 LLM
                    trace_ctx.add_event(crate::trace::TraceEvent::new(crate::trace::TraceEventType::Custom("LLMChat".to_string())));
                    let chat_result = handle_chat_v2(message).await;
                    
                    // 添加助手消息
                    let _ = state.session_manager.add_assistant_message(&session_id, &chat_result, None).await;

                    // 记录响应
                    trace_ctx.add_event(crate::trace::TraceEvent::new(crate::trace::TraceEventType::ResponseSent)
                        .with_data("response_length", serde_json::json!(chat_result.len())));
                    trace_ctx.finish();
                    let _ = state.trace_logger.finish_trace(&mut trace_ctx).await;

                    Json(AIChatV2Response {
                        success: true,
                        message: chat_result,
                        data: None,
                        suggestions: vec![
                            "记录一个想法".to_string(),
                            "查看我的任务".to_string(),
                        ],
                        decision: serde_json::to_value(&result.decision).unwrap_or_default(),
                        processing_time_ms: result.processing_time_ms,
                        session_id,
                        trace_id: Some(trace_id.clone()),
                        list_meta: None,
                        form_action: None,
                    })
                }
            }
        }
        Err(e) => {
            trace_ctx.record_error(&e.to_string(), Some("routing"));
            trace_ctx.finish();
            let _ = state.trace_logger.finish_trace(&mut trace_ctx).await;
            
            Json(AIChatV2Response {
                success: false,
                message: format!("路由失败: {}", e),
                data: None,
                suggestions: vec![],
                decision: serde_json::json!({}),
                processing_time_ms: start.elapsed().as_millis() as u64,
                session_id,
                trace_id: Some(trace_id),
                list_meta: None,
                form_action: None,
            })
        }
    }
}

/// 处理待完成的意图
/// 
/// 当用户之前触发了一个需要参数的意图（如创建任务），系统要求补充参数，
/// 用户现在输入了补充内容，这个函数会继续完成之前的意图。
async fn handle_pending_intent(
    state: &Arc<ApiState>,
    session_id: &str,
    user_input: &str,
    mut pending: crate::session::PendingIntent,
    start: std::time::Instant,
) -> Json<AIChatV2Response> {
    tracing::info!(
        "Handling pending_intent: skill={}, current_field={:?}, input={}",
        pending.skill_id,
        pending.current_field,
        user_input
    );

    // 填充当前缺失的字段
    if let Some(field) = pending.current_field.clone() {
        pending.fill_argument(&field, serde_json::Value::String(user_input.to_string()));
    }

    // 检查是否还有缺失的字段
    if !pending.is_complete() {
        // 还有缺失字段，继续请求
        let next_field = pending.next_field().map(|s| s.to_string()).unwrap_or_else(|| "内容".to_string());
        let message = format!("好的，请继续提供{}", get_field_display_name(&next_field));
        
        // 更新 pending_intent
        let _ = state.session_manager.set_pending_intent(session_id, pending).await;
        
        // 添加助手消息
        let _ = state.session_manager.add_assistant_message(session_id, &message, None).await;

        return Json(AIChatV2Response {
            success: true,
            message,
            data: Some(serde_json::json!({
                "type": "clarify",
                "pending_field": next_field.clone(),
            })),
            suggestions: vec![],
            decision: serde_json::json!({ "type": "pending_intent" }),
            processing_time_ms: start.elapsed().as_millis() as u64,
            session_id: session_id.to_string(),
            trace_id: None,
            list_meta: None,
            form_action: None,
        });
    }

    // 所有参数已收集完毕，执行技能
    tracing::info!(
        "Pending intent complete, executing skill: {} with args: {:?}",
        pending.skill_id,
        pending.collected_args
    );

    // 清除 pending_intent
    let _ = state.session_manager.clear_pending_intent(session_id).await;

    // 执行技能
    let exec_result = execute_skill_v2_with_session(
        state,
        session_id,
        &pending.skill_id,
        pending.collected_args.clone(),
    ).await;

    match exec_result {
        Ok((exec, list_meta)) => {
            // 添加助手消息
            let _ = state.session_manager.add_assistant_message(
                session_id,
                &exec.message,
                Some(&pending.skill_id)
            ).await;

            // 检查是否需要返回表单动作
            let form_action = get_form_actions_for_skill(&pending.skill_id, &exec.suggestions);

            Json(AIChatV2Response {
                success: true,
                message: exec.message,
                data: exec.data,
                suggestions: exec.suggestions,
                decision: serde_json::json!({
                    "type": "Execute",
                    "skill_id": pending.skill_id,
                    "from_pending": true,
                }),
                processing_time_ms: start.elapsed().as_millis() as u64,
                session_id: session_id.to_string(),
                trace_id: None,
                list_meta,
                form_action,
            })
        }
        Err(e) => {
            let message = format!("执行失败: {}", e);
            let _ = state.session_manager.add_assistant_message(session_id, &message, None).await;

            Json(AIChatV2Response {
                success: false,
                message,
                data: None,
                suggestions: vec!["重试".to_string()],
                decision: serde_json::json!({ "type": "error" }),
                processing_time_ms: start.elapsed().as_millis() as u64,
                session_id: session_id.to_string(),
                trace_id: None,
                list_meta: None,
                form_action: None,
            })
        }
    }
}

/// 获取技能的必填字段
async fn get_skill_required_fields(state: &Arc<ApiState>, skill_id: &str) -> Vec<String> {
    let registry = state.skill_router.registry.read().await;
    if let Some(skill) = registry.get(skill_id, None) {
        skill.args_schema
            .get("required")
            .and_then(|r| r.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default()
    } else {
        vec![]
    }
}

/// 获取字段的显示名称
fn get_field_display_name(field: &str) -> &str {
    match field {
        "title" => "任务标题",
        "content" => "内容",
        "description" => "描述",
        "due_date" => "截止日期",
        "priority" => "优先级",
        "query" => "搜索内容",
        _ => field,
    }
}

/// 根据技能和建议获取表单动作
fn get_form_actions_for_skill(skill_id: &str, suggestions: &[String]) -> Option<crate::skill::types::FormAction> {
    use crate::skill::types::{FormAction, create_task_form, create_entry_form, search_form};
    
    // 检查是否有"创建新任务"建议
    if suggestions.iter().any(|s| s.contains("创建") && s.contains("任务")) {
        return Some(FormAction::new("创建新任务", create_task_form()));
    }
    
    // 检查是否有"搜索"建议
    if suggestions.iter().any(|s| s.contains("搜索") || s.contains("查找")) {
        return Some(FormAction::new("搜索", search_form()));
    }
    
    // 根据技能类型返回对应的表单
    match skill_id {
        "builtin.list_tasks" => {
            // 列表任务后，提供创建任务的表单
            Some(FormAction::new("创建新任务", create_task_form()))
        }
        "builtin.list_entries" | "builtin.search" => {
            // 列表/搜索记录后，提供创建记录的表单
            Some(FormAction::new("记录想法", create_entry_form()))
        }
        _ => None,
    }
}

/// 处理上下文感知动作
async fn handle_contextual_action(
    state: &Arc<ApiState>,
    session_id: &str,
    action: ContextualAction,
    start: std::time::Instant,
) -> Json<AIChatV2Response> {
    match action {
        ContextualAction::SelectItem(item) => {
            // 用户选择了列表项，获取详情
            let (message, data) = get_item_detail(state, &item).await;
            
            let _ = state.session_manager.add_assistant_message(session_id, &message, None).await;
            
            Json(AIChatV2Response {
                success: true,
                message,
                data: Some(data),
                suggestions: vec!["返回列表".to_string(), "继续操作".to_string()],
                decision: serde_json::json!({"type": "select_item", "item": item}),
                processing_time_ms: start.elapsed().as_millis() as u64,
                session_id: session_id.to_string(),
                trace_id: None,
                list_meta: None,
                form_action: None,
            })
        }
        ContextualAction::NextPage { list_type, next_page, query } => {
            // 加载下一页
            let (exec, list_meta) = load_page(state, session_id, &list_type, next_page, query.as_deref()).await;
            
            let _ = state.session_manager.add_assistant_message(session_id, &exec.message, None).await;
            
            Json(AIChatV2Response {
                success: true,
                message: exec.message,
                data: exec.data,
                suggestions: exec.suggestions,
                decision: serde_json::json!({"type": "next_page", "page": next_page}),
                processing_time_ms: start.elapsed().as_millis() as u64,
                session_id: session_id.to_string(),
                trace_id: None,
                list_meta,
                form_action: None,
            })
        }
        ContextualAction::PrevPage { list_type, prev_page, query } => {
            // 加载上一页
            let (exec, list_meta) = load_page(state, session_id, &list_type, prev_page, query.as_deref()).await;
            
            let _ = state.session_manager.add_assistant_message(session_id, &exec.message, None).await;
            
            Json(AIChatV2Response {
                success: true,
                message: exec.message,
                data: exec.data,
                suggestions: exec.suggestions,
                decision: serde_json::json!({"type": "prev_page", "page": prev_page}),
                processing_time_ms: start.elapsed().as_millis() as u64,
                session_id: session_id.to_string(),
                trace_id: None,
                list_meta,
                form_action: None,
            })
        }
        ContextualAction::InvalidSelection { index, max } => {
            let message = format!("无效的选择：{}。请输入 1 到 {} 之间的数字。", index, max);
            let _ = state.session_manager.add_assistant_message(session_id, &message, None).await;
            
            Json(AIChatV2Response {
                success: false,
                message,
                data: None,
                suggestions: vec![],
                decision: serde_json::json!({"type": "invalid_selection"}),
                processing_time_ms: start.elapsed().as_millis() as u64,
                session_id: session_id.to_string(),
                trace_id: None,
                list_meta: None,
                form_action: None,
            })
        }
        ContextualAction::NoMorePages => {
            let message = "已经是最后一页了。".to_string();
            let _ = state.session_manager.add_assistant_message(session_id, &message, None).await;
            
            Json(AIChatV2Response {
                success: true,
                message,
                data: None,
                suggestions: vec!["返回".to_string()],
                decision: serde_json::json!({"type": "no_more_pages"}),
                processing_time_ms: start.elapsed().as_millis() as u64,
                session_id: session_id.to_string(),
                trace_id: None,
                list_meta: None,
                form_action: None,
            })
        }
        ContextualAction::FirstPage => {
            let message = "已经是第一页了。".to_string();
            let _ = state.session_manager.add_assistant_message(session_id, &message, None).await;
            
            Json(AIChatV2Response {
                success: true,
                message,
                data: None,
                suggestions: vec!["下一页".to_string()],
                decision: serde_json::json!({"type": "first_page"}),
                processing_time_ms: start.elapsed().as_millis() as u64,
                session_id: session_id.to_string(),
                trace_id: None,
                list_meta: None,
                form_action: None,
            })
        }
        ContextualAction::ClearContext => {
            let _ = state.session_manager.clear_list_context(session_id).await;
            let message = "已返回。有什么我可以帮你的吗？".to_string();
            let _ = state.session_manager.add_assistant_message(session_id, &message, None).await;
            
            Json(AIChatV2Response {
                success: true,
                message,
                data: None,
                suggestions: vec!["查看任务".to_string(), "记录想法".to_string()],
                decision: serde_json::json!({"type": "clear_context"}),
                processing_time_ms: start.elapsed().as_millis() as u64,
                session_id: session_id.to_string(),
                trace_id: None,
                list_meta: None,
                form_action: None,
            })
        }
        ContextualAction::Confirm | ContextualAction::Cancel | ContextualAction::None => {
            // 这些情况不应该到达这里
            Json(AIChatV2Response {
                success: true,
                message: "好的。".to_string(),
                data: None,
                suggestions: vec![],
                decision: serde_json::json!({}),
                processing_time_ms: start.elapsed().as_millis() as u64,
                session_id: session_id.to_string(),
                trace_id: None,
                list_meta: None,
                form_action: None,
            })
        }
    }
}

/// 获取列表项详情
async fn get_item_detail(
    state: &Arc<ApiState>,
    item: &ListItem,
) -> (String, serde_json::Value) {
    let conn = match state.db.get_conn() {
        Ok(c) => c,
        Err(e) => {
            return (format!("获取详情失败: {}", e), serde_json::json!({}));
        }
    };

    match item.item_type.as_str() {
        "task" => {
            match TaskRepository::get(&conn, &item.id) {
                Ok(task) => {
                    let message = format!(
                        "📋 任务详情\n\n**标题**：{}\n**状态**：{}\n**优先级**：{}\n**创建时间**：{}",
                        task.title,
                        match task.status.as_str() {
                            "pending" => "待处理",
                            "completed" => "已完成",
                            _ => &task.status,
                        },
                        task.priority,
                        format_timestamp(task.created_at),
                    );
                    (message, serde_json::to_value(&task).unwrap_or_default())
                }
                Err(e) => (format!("获取任务详情失败: {}", e), serde_json::json!({})),
            }
        }
        "entry" => {
            match EntryRepository::get(&conn, &item.id) {
                Ok(entry) => {
                    let message = format!(
                        "📝 记录详情\n\n**类型**：{}\n**内容**：{}\n**创建时间**：{}",
                        match entry.entry_type.as_str() {
                            "note" => "笔记",
                            "idea" => "想法",
                            "task" => "任务",
                            "diary" => "日记",
                            _ => &entry.entry_type,
                        },
                        entry.content,
                        format_timestamp(entry.created_at),
                    );
                    (message, serde_json::to_value(&entry).unwrap_or_default())
                }
                Err(e) => (format!("获取记录详情失败: {}", e), serde_json::json!({})),
            }
        }
        _ => (format!("未知类型: {}", item.item_type), serde_json::json!({})),
    }
}

/// 加载指定页
async fn load_page(
    state: &Arc<ApiState>,
    session_id: &str,
    list_type: &str,
    page: i32,
    query: Option<&str>,
) -> (ExecutionResult, Option<ListMeta>) {
    let page_size = 10;
    
    // 数据库查询结果 - 在 await 之前完成所有同步操作
    enum QueryResult {
        Tasks {
            tasks: Vec<Task>,
            total: i64,
            start: usize,
            items: Vec<ListItem>,
            ctx: ListContext,
        },
        Entries {
            entries: Vec<Entry>,
            total: i64,
            items: Vec<ListItem>,
            ctx: ListContext,
        },
        Error(String),
        UnknownType(String),
    }
    
    let query_result = {
        let conn = match state.db.get_conn() {
            Ok(c) => c,
            Err(e) => {
                return (ExecutionResult {
                    success: false,
                    message: format!("数据库错误: {}", e),
                    data: None,
                    suggestions: vec![],
                }, None);
            }
        };
        
        match list_type {
            "tasks" => {
                let list_query = TaskListQuery::default();
                match TaskRepository::list(&conn, &list_query) {
                    Ok(all_tasks) => {
                        let total = all_tasks.len() as i64;
                        let start = ((page - 1) * page_size) as usize;
                        let end = std::cmp::min(start + page_size as usize, all_tasks.len());
                        let tasks: Vec<_> = all_tasks.into_iter().skip(start).take(end - start).collect();
                        
                        let items: Vec<ListItem> = tasks.iter().enumerate().map(|(i, t)| {
                            ListItem::new(start + i + 1, &t.id, &t.title, "task")
                        }).collect();
                        
                        let ctx = ListContext::new("tasks", items.clone(), total)
                            .with_pagination(page, page_size);
                        
                        QueryResult::Tasks { tasks, total, start, items, ctx }
                    }
                    Err(e) => QueryResult::Error(format!("获取任务失败: {}", e)),
                }
            }
            "entries" | "search" => {
                let list_query = EntryListQuery {
                    page: Some(page),
                    page_size: Some(page_size),
                    keyword: query.map(|s| s.to_string()),
                    ..Default::default()
                };
                
                match EntryRepository::list(&conn, &list_query) {
                    Ok(result) => {
                        let items: Vec<ListItem> = result.entries.iter().enumerate().map(|(i, e)| {
                            let title: String = e.content.chars().take(30).collect();
                            ListItem::new(i + 1, &e.id, &title, "entry")
                        }).collect();
                        
                        let mut ctx = ListContext::new("entries", items.clone(), result.total)
                            .with_pagination(page, page_size);
                        if let Some(q) = query {
                            ctx = ctx.with_query(q);
                        }
                        
                        QueryResult::Entries { entries: result.entries, total: result.total, items, ctx }
                    }
                    Err(e) => QueryResult::Error(format!("获取记录失败: {}", e)),
                }
            }
            _ => QueryResult::UnknownType(list_type.to_string()),
        }
    }; // conn 在这里被 drop
    
    // 现在可以安全地调用 await
    match query_result {
        QueryResult::Tasks { tasks, total, start, items: _, ctx } => {
            let list_meta = ListMeta::from(&ctx);
            let _ = state.session_manager.set_list_context(session_id, ctx).await;
            
            let mut message = format!("第 {} 页任务（共 {} 条）：\n\n", page, total);
            for (i, task) in tasks.iter().enumerate() {
                let status = if task.status == "completed" { "✅" } else { "⬜" };
                message.push_str(&format!("{}. {} {}\n", start + i + 1, status, task.title));
            }
            
            (ExecutionResult {
                success: true,
                message,
                data: Some(serde_json::json!({"tasks": tasks})),
                suggestions: vec!["下一页".to_string(), "返回".to_string()],
            }, Some(list_meta))
        }
        QueryResult::Entries { entries, total, items: _, ctx } => {
            let list_meta = ListMeta::from(&ctx);
            let _ = state.session_manager.set_list_context(session_id, ctx).await;
            
            let mut message = format!("第 {} 页记录（共 {} 条）：\n\n", page, total);
            for (i, entry) in entries.iter().enumerate() {
                let preview: String = entry.content.chars().take(40).collect();
                message.push_str(&format!("{}. {}\n", i + 1, preview));
            }
            
            (ExecutionResult {
                success: true,
                message,
                data: Some(serde_json::json!({"entries": entries})),
                suggestions: vec!["下一页".to_string(), "返回".to_string()],
            }, Some(list_meta))
        }
        QueryResult::Error(msg) => (ExecutionResult {
            success: false,
            message: msg,
            data: None,
            suggestions: vec![],
        }, None),
        QueryResult::UnknownType(t) => (ExecutionResult {
            success: false,
            message: format!("未知列表类型: {}", t),
            data: None,
            suggestions: vec![],
        }, None),
    }
}

/// 格式化时间戳
fn format_timestamp(ts: i64) -> String {
    use chrono::{TimeZone, Utc};
    Utc.timestamp_millis_opt(ts)
        .single()
        .map(|dt| dt.format("%Y-%m-%d %H:%M").to_string())
        .unwrap_or_else(|| "未知时间".to_string())
}

/// 执行技能 V2
///
/// P1-1 重构：写操作统一走 EffectsManager
async fn execute_skill_v2(
    state: &Arc<ApiState>,
    skill_id: &str,
    arguments: serde_json::Value,
) -> Result<ExecutionResult, String> {
    use crate::effects::{Effect, EffectOperation};
    
    // 读操作仍使用 IntentRouter（向后兼容）
    let intent_router = IntentRouter::new();
    
    match skill_id {
        "builtin.list_tasks" => {
            let intent = crate::intent::Intent::ManageTask {
                action: crate::intent::TaskAction::List,
                task_id: None,
                content: None,
            };
            intent_router.execute(&intent, Some(&*state.db)).await
                .map_err(|e| e.to_string())
        }
        "builtin.list_entries" => {
            let intent = crate::intent::Intent::Search {
                query: String::new(),
                filters: None,
            };
            intent_router.execute(&intent, Some(&*state.db)).await
                .map_err(|e| e.to_string())
        }
        "builtin.search" => {
            let query = arguments.get("query")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let intent = crate::intent::Intent::Search {
                query: query.to_string(),
                filters: None,
            };
            intent_router.execute(&intent, Some(&*state.db)).await
                .map_err(|e| e.to_string())
        }
        // P1-1: 写操作走 EffectsManager
        "builtin.create_entry" => {
            let content = arguments.get("content")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            
            let trace_id = uuid::Uuid::new_v4().to_string();
            let plan_id = uuid::Uuid::new_v4().to_string();
            let session_id = "system"; // TODO: 从调用上下文获取
            
            let data = serde_json::json!({
                "content": content,
                "entry_type": "note",
                "security_level": 1,
            });
            
            let mut effect = Effect::new(
                &plan_id,
                &trace_id,
                session_id,
                EffectOperation::Create,
                "entry",
                data,
            );
            
            match state.effects_manager.apply(&mut effect).await {
                Ok(result) => Ok(ExecutionResult {
                    success: true,
                    message: result.message,
                    data: result.data,
                    suggestions: vec!["查看我的记录".to_string()],
                }),
                Err(e) => Err(e.to_string()),
            }
        }
        // P1-1: 写操作走 EffectsManager
        "builtin.create_task" => {
            let title = arguments.get("title")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let description = arguments.get("description")
                .and_then(|v| v.as_str());
            let priority = arguments.get("priority")
                .and_then(|v| v.as_i64())
                .map(|p| p as i32);
            let due_date = arguments.get("due_date")
                .and_then(|v| v.as_i64())
                .or_else(|| arguments.get("due_time").and_then(|v| v.as_i64()));
            
            let trace_id = uuid::Uuid::new_v4().to_string();
            let plan_id = uuid::Uuid::new_v4().to_string();
            let session_id = "system"; // TODO: 从调用上下文获取
            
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
            
            let mut effect = Effect::new(
                &plan_id,
                &trace_id,
                session_id,
                EffectOperation::Create,
                "task",
                data,
            );
            
            match state.effects_manager.apply(&mut effect).await {
                Ok(result) => Ok(ExecutionResult {
                    success: true,
                    message: format!("✅ 已创建任务「{}」", title),
                    data: result.data,
                    suggestions: vec!["查看我的任务".to_string(), "创建另一个任务".to_string()],
                }),
                Err(e) => Err(e.to_string()),
            }
        }
        "builtin.help" => {
            // 从 SkillRegistry 生成帮助信息
            let registry = state.skill_registry.read().await;
            let skills = registry.list_enabled();
            
            let mut help_text = String::from("👋 **HyperAssist 帮助**\n\n我可以帮你：\n\n");
            
            // 按类别分组显示
            let mut read_skills = Vec::new();
            let mut write_skills = Vec::new();
            let mut other_skills = Vec::new();
            
            for skill in &skills {
                if skill.id == "builtin.help" || skill.id == "builtin.conversation" {
                    continue;
                }
                
                let example = skill.examples.first()
                    .map(|e| e.input_text.as_str())
                    .unwrap_or("");
                
                let entry = format!("• **{}** - {}\n  试试: \"{}\"", 
                    skill.name, 
                    skill.description_short,
                    example
                );
                
                if skill.side_effect {
                    write_skills.push(entry);
                } else if skill.tags.iter().any(|t| t == "query" || t == "search") {
                    read_skills.push(entry);
                } else {
                    other_skills.push(entry);
                }
            }
            
            if !read_skills.is_empty() {
                help_text.push_str("📖 **查询**\n");
                help_text.push_str(&read_skills.join("\n"));
                help_text.push_str("\n\n");
            }
            
            if !write_skills.is_empty() {
                help_text.push_str("✏️ **创建与修改**\n");
                help_text.push_str(&write_skills.join("\n"));
                help_text.push_str("\n\n");
            }
            
            if !other_skills.is_empty() {
                help_text.push_str("🔧 **其他**\n");
                help_text.push_str(&other_skills.join("\n"));
                help_text.push_str("\n\n");
            }
            
            help_text.push_str("💡 你可以用自然语言告诉我你想做什么！");
            
            Ok(ExecutionResult {
                success: true,
                message: help_text,
                data: None,
                suggestions: vec![
                    "我有什么任务".to_string(),
                    "记录一个想法".to_string(),
                    "搜索会议记录".to_string(),
                ],
            })
        }
        "builtin.conversation" => {
            let message = arguments.get("message")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let intent = crate::intent::Intent::Conversation {
                message: message.to_string(),
            };
            intent_router.execute(&intent, Some(&*state.db)).await
                .map_err(|e| e.to_string())
        }
        _ => {
            // 未知技能，返回错误
            Err(format!("未知技能: {}", skill_id))
        }
    }
}

/// 执行技能 V2（带会话上下文支持）
/// 
/// 在执行技能后，如果返回列表数据，会自动保存到会话上下文中
async fn execute_skill_v2_with_session(
    state: &Arc<ApiState>,
    session_id: &str,
    skill_id: &str,
    arguments: serde_json::Value,
) -> Result<(ExecutionResult, Option<ListMeta>), String> {
    // 先执行原来的技能
    let result = execute_skill_v2(state, skill_id, arguments).await?;
    
    // 检查返回数据是否包含列表，如果是，保存到会话上下文
    let list_meta = if let Some(data) = &result.data {
        // 检查是否是任务列表
        if skill_id == "builtin.list_tasks" {
            if let Some(tasks) = data.get("tasks").and_then(|t| t.as_array()) {
                let total = data.get("total").and_then(|t| t.as_i64()).unwrap_or(tasks.len() as i64);
                let items: Vec<ListItem> = tasks.iter().enumerate().filter_map(|(i, t)| {
                    let id = t.get("id").and_then(|v| v.as_str())?;
                    // 优先使用 title 字段，兼容 content 字段
                    let title = t.get("title").and_then(|v| v.as_str())
                        .or_else(|| t.get("content").and_then(|v| v.as_str()))
                        .unwrap_or("无标题");
                    Some(ListItem::new(i + 1, id, title, "task"))
                }).collect();
                
                if !items.is_empty() {
                    let ctx = ListContext::new("tasks", items, total);
                    let list_meta = ListMeta::from(&ctx);
                    let _ = state.session_manager.set_list_context(session_id, ctx).await;
                    return Ok((result, Some(list_meta)));
                }
            }
        }
        // 检查是否是记录/搜索列表
        else if skill_id == "builtin.list_entries" || skill_id == "builtin.search" {
            if let Some(entries) = data.get("entries").and_then(|e| e.as_array()) {
                let total = data.get("total").and_then(|t| t.as_i64()).unwrap_or(entries.len() as i64);
                let query = data.get("query").and_then(|q| q.as_str());
                
                let items: Vec<ListItem> = entries.iter().enumerate().filter_map(|(i, e)| {
                    let id = e.get("id").and_then(|v| v.as_str())?;
                    let content = e.get("content").and_then(|v| v.as_str()).unwrap_or("无内容");
                    let title: String = content.chars().take(30).collect();
                    Some(ListItem::new(i + 1, id, &title, "entry"))
                }).collect();
                
                if !items.is_empty() {
                    let mut ctx = ListContext::new("entries", items, total);
                    if let Some(q) = query {
                        ctx = ctx.with_query(q);
                    }
                    let list_meta = ListMeta::from(&ctx);
                    let _ = state.session_manager.set_list_context(session_id, ctx).await;
                    return Ok((result, Some(list_meta)));
                }
            }
        }
        
        None
    } else {
        None
    };
    
    Ok((result, list_meta))
}

/// 处理对话 V2
async fn handle_chat_v2(message: &str) -> String {
    match get_api_key_from_env() {
        Some(api_key) => {
            let client = BailianClient::new(&api_key);
            let messages = vec![
                BailianMessage {
                    role: "system".to_string(),
                    content: "你是 HyperAssist 的 AI 助手，一个智能的个人信息管理工具。你可以帮助用户记录想法、搜索信息、管理任务。请用简洁友好的方式回复用户。".to_string(),
                },
                BailianMessage {
                    role: "user".to_string(),
                    content: message.to_string(),
                },
            ];

            match client.chat("qwen-turbo", messages, 0.7, Some(500)).await {
                Ok((response, _)) => response,
                Err(e) => format!("对话失败: {}", e),
            }
        }
        None => {
            "抱歉，AI 服务暂不可用。请确保已配置 API Key。".to_string()
        }
    }
}

/// 获取快捷建议
async fn ai_suggestions() -> Json<Vec<serde_json::Value>> {
    Json(vec![
        serde_json::json!({
            "text": "记录一个想法",
            "icon": "lightbulb",
            "shortcut": "记:"
        }),
        serde_json::json!({
            "text": "搜索记录",
            "icon": "search",
            "shortcut": "?"
        }),
        serde_json::json!({
            "text": "创建任务",
            "icon": "task",
            "shortcut": "/task"
        }),
        serde_json::json!({
            "text": "今日总结",
            "icon": "chart",
            "shortcut": "总结"
        }),
        serde_json::json!({
            "text": "帮助",
            "icon": "help",
            "shortcut": "帮助"
        }),
    ])
}

// ==================== Agent 处理函数 ====================

/// 获取可用的 Agent 工具列表
async fn get_agent_tools() -> Json<Vec<AgentToolInfo>> {
    Json(crate::commands::agent::get_agent_tools())
}

/// 获取模型级别配置信息
async fn get_model_tiers() -> Json<Vec<ModelTierInfo>> {
    let router = ModelRouter::default();
    Json(router.get_tier_info())
}

/// 获取当前模型配置
async fn get_model_config() -> Json<ModelTierConfig> {
    Json(ModelTierConfig::default())
}

/// 更新模型配置
#[derive(serde::Deserialize)]
struct UpdateModelConfigRequest {
    basic: Option<String>,
    standard: Option<String>,
    advanced: Option<String>,
}

async fn update_model_config(
    Json(request): Json<UpdateModelConfigRequest>,
) -> Result<Json<ModelTierConfig>, (StatusCode, String)> {
    let mut config = ModelTierConfig::default();
    
    if let Some(basic) = request.basic {
        config.basic = basic;
    }
    if let Some(standard) = request.standard {
        config.standard = standard;
    }
    if let Some(advanced) = request.advanced {
        config.advanced = advanced;
    }
    
    // TODO: 保存到配置文件
    tracing::info!("Model config updated: {:?}", config);
    
    Ok(Json(config))
}

/// 评估任务复杂度请求
#[derive(serde::Deserialize)]
struct AssessComplexityRequest {
    intent: String,
    #[serde(rename = "estimatedSteps")]
    estimated_steps: Option<usize>,
}

/// 评估任务复杂度
async fn assess_task_complexity(
    Json(request): Json<AssessComplexityRequest>,
) -> Json<ComplexityAssessment> {
    let router = ModelRouter::default();
    Json(router.assess_agent_complexity(&request.intent, request.estimated_steps.unwrap_or(3)))
}

/// 模型推荐响应
#[derive(serde::Serialize)]
struct ModelRecommendationResponse {
    model: String,
    tier: ModelTier,
    assessment: ComplexityAssessment,
}

/// 获取推荐的模型
async fn get_recommended_model(
    Json(request): Json<AssessComplexityRequest>,
) -> Json<ModelRecommendationResponse> {
    let planner = crate::agent::Planner::new();
    let (model, assessment) = planner.get_recommended_model(&request.intent, request.estimated_steps.unwrap_or(3));
    
    Json(ModelRecommendationResponse {
        model: model.to_string(),
        tier: assessment.recommended_tier,
        assessment,
    })
}

// ==================== Skill 处理函数 (新一代 AI OS Skill 系统) ====================

use crate::skill::types::{SkillBrief, SkillMatch, SkillResult, SkillCall, CallerContext};
use crate::skill::recognizer::AIIntentRecognizer;
use crate::skill::executor::SkillExecutor;
use crate::skill::trace::TraceContext;

#[derive(serde::Deserialize)]
struct RecognizeSkillRequest {
    input: String,
    security_level: Option<u8>,
}

#[derive(serde::Serialize)]
struct RecognizeSkillResponse {
    match_result: SkillMatch,
    trace_id: String,
}

/// 识别用户意图
async fn recognize_skill(
    State(state): State<Arc<ApiState>>,
    Json(request): Json<RecognizeSkillRequest>,
) -> Result<Json<RecognizeSkillResponse>, (StatusCode, String)> {
    let recognizer = AIIntentRecognizer::new(state.skill_registry.clone());
    let mut trace = TraceContext::new();
    
    let match_result = recognizer.recognize(&request.input, &mut trace).await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    
    Ok(Json(RecognizeSkillResponse {
        trace_id: trace.trace_id.clone(),
        match_result,
    }))
}

#[derive(serde::Deserialize)]
struct ExecuteSkillRequest {
    skill_id: String,
    arguments: serde_json::Value,
    trace_id: Option<String>,
    security_level: Option<u8>,
    dry_run: Option<bool>,
    idempotency_key: Option<String>,
}

/// 执行 Skill
async fn execute_skill(
    State(state): State<Arc<ApiState>>,
    Json(request): Json<ExecuteSkillRequest>,
) -> Result<Json<SkillResult>, (StatusCode, String)> {
    // Phase 1: 使用已配置的 SkillExecutor
    let executor = state.skill_executor.read().await;
    let mut trace = TraceContext::new();
    if let Some(tid) = request.trace_id {
        trace.trace_id = tid;
    }
    
    let mut call = SkillCall::new(&request.skill_id, request.arguments.clone())
        .with_trace_id(&trace.trace_id)
        .with_context(CallerContext::new("")
            .with_security_level(request.security_level.unwrap_or(1)));
    
    if let Some(dry_run) = request.dry_run {
        call = call.with_dry_run(dry_run);
    }
    if let Some(key) = request.idempotency_key {
        call = call.with_idempotency_key(key);
    }
    
    let result = executor.execute(call, &mut trace).await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    
    Ok(Json(result))
}

#[derive(serde::Deserialize)]
struct RunSkillRequest {
    input: String,
    security_level: Option<u8>,
}

/// 识别并执行（一体化接口）
async fn recognize_and_execute(
    State(state): State<Arc<ApiState>>,
    Json(request): Json<RunSkillRequest>,
) -> Result<Json<SkillResult>, (StatusCode, String)> {
    let recognizer = AIIntentRecognizer::new(state.skill_registry.clone());
    // Phase 1: 使用已配置的 SkillExecutor
    let executor = state.skill_executor.read().await;
    let mut trace = TraceContext::new();
    
    // 识别意图
    let match_result = recognizer.recognize(&request.input, &mut trace).await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    
    // 如果需要确认，返回需要确认的状态
    if match_result.requires_confirmation {
        return Ok(Json(SkillResult::requires_confirmation(
            uuid::Uuid::new_v4().to_string(),
            trace.trace_id.clone(),
            match_result.confirmation_prompt.unwrap_or_else(|| "是否继续执行？".to_string()),
        )));
    }
    
    // 参数校验未通过
    if !match_result.validation_passed {
        return Ok(Json(SkillResult::failed(
            uuid::Uuid::new_v4().to_string(),
            trace.trace_id.clone(),
            crate::skill::types::SkillError::validation(
                match_result.validation_errors.join("; ")
            ),
        )));
    }
    
    // 执行
    let call = SkillCall::new(&match_result.skill_id, match_result.arguments.clone())
        .with_trace_id(&trace.trace_id)
        .with_context(CallerContext::new(&request.input)
            .with_security_level(request.security_level.unwrap_or(1)));
    
    let result = executor.execute(call, &mut trace).await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    
    Ok(Json(result))
}

#[derive(serde::Serialize)]
struct ListSkillsResponse {
    skills: Vec<SkillBrief>,
    total: usize,
}

/// 获取所有可用的 Skills 列表
async fn list_skills(
    State(state): State<Arc<ApiState>>,
) -> Result<Json<ListSkillsResponse>, (StatusCode, String)> {
    let registry = state.skill_registry.read().await;
    let skills = registry.to_brief_list();
    let total = skills.len();
    Ok(Json(ListSkillsResponse { skills, total }))
}

#[derive(serde::Serialize)]
struct SkillDetailResponse {
    skill: Option<crate::skill::types::Skill>,
    found: bool,
}

/// 获取 Skill 详情
async fn get_skill_detail(
    State(state): State<Arc<ApiState>>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<SkillDetailResponse>, (StatusCode, String)> {
    let registry = state.skill_registry.read().await;
    let skill = registry.get(&id, None).cloned();
    let found = skill.is_some();
    Ok(Json(SkillDetailResponse { skill, found }))
}

#[derive(serde::Serialize)]
struct SkillStatsResponse {
    total_skills: usize,
    builtin_count: usize,
    mcp_count: usize,
    plugin_count: usize,
    enabled_count: usize,
    by_risk_level: std::collections::HashMap<String, usize>,
}

/// 获取 Skill 统计信息
async fn skill_stats(
    State(state): State<Arc<ApiState>>,
) -> Result<Json<SkillStatsResponse>, (StatusCode, String)> {
    let registry = state.skill_registry.read().await;
    
    let all_skills = registry.list_all();
    let enabled_skills = registry.list_enabled();
    
    let builtin_count = registry.list_by_source("builtin").len();
    let mcp_count = registry.list_by_source("mcp").len();
    let plugin_count = registry.list_by_source("plugin").len();
    
    let mut by_risk_level = std::collections::HashMap::new();
    for skill in &enabled_skills {
        let level = format!("{:?}", skill.risk_level);
        *by_risk_level.entry(level).or_insert(0) += 1;
    }
    
    Ok(Json(SkillStatsResponse {
        total_skills: all_skills.len(),
        builtin_count,
        mcp_count,
        plugin_count,
        enabled_count: enabled_skills.len(),
        by_risk_level,
    }))
}

// ==================== 健康检查 ====================

async fn health_check(
    State(state): State<Arc<ApiState>>,
) -> Json<serde_json::Value> {
    let job_stats = state.job_manager.stats();
    Json(serde_json::json!({
        "status": "ok",
        "service": "HyperAssist HTTP API",
        "version": "0.1.0",
        "aiEnabled": true,
        "jobStats": {
            "queued": job_stats.queued,
            "running": job_stats.running,
            "done": job_stats.done,
            "failed": job_stats.failed
        }
    }))
}

// ==================== Trace 日志 API ====================

/// 获取会话的所有 Trace 日志
async fn get_session_traces(
    State(state): State<Arc<ApiState>>,
    Path(session_id): Path<String>,
) -> Json<serde_json::Value> {
    let traces = state.trace_logger.get_session_traces(&session_id, 50).await;
    
    let trace_list: Vec<serde_json::Value> = traces
        .iter()
        .map(|t| serde_json::json!({
            "trace_id": t.trace_id,
            "session_id": t.session_id,
            "start_time": t.start_time,
            "end_time": t.end_time,
            "duration_ms": t.duration_ms(),
            "event_count": t.events.len(),
            "events": t.events.iter().map(|e| serde_json::json!({
                "event_id": e.event_id,
                "event_type": format!("{:?}", e.event_type),
                "timestamp": e.timestamp,
                "duration_ms": e.duration_ms,
                "data": e.data,
            })).collect::<Vec<_>>(),
            "metadata": t.metadata,
        }))
        .collect();
    
    Json(serde_json::json!({
        "session_id": session_id,
        "traces": trace_list,
        "count": trace_list.len(),
    }))
}

/// 获取单个 Trace 的详细信息
async fn get_trace_detail(
    State(state): State<Arc<ApiState>>,
    Path(trace_id): Path<String>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    match state.trace_logger.get_trace(&trace_id).await {
        Some(trace) => {
            Ok(Json(serde_json::json!({
                "trace_id": trace.trace_id,
                "session_id": trace.session_id,
                "span_id": trace.span_id,
                "parent_span_id": trace.parent_span_id,
                "start_time": trace.start_time,
                "end_time": trace.end_time,
                "duration_ms": trace.duration_ms(),
                "events": trace.events.iter().map(|e| serde_json::json!({
                    "event_id": e.event_id,
                    "event_type": format!("{:?}", e.event_type),
                    "timestamp": e.timestamp,
                    "duration_ms": e.duration_ms,
                    "data": e.data,
                })).collect::<Vec<serde_json::Value>>(),
                "metadata": trace.metadata,
            })))
        }
        None => Err((StatusCode::NOT_FOUND, format!("Trace not found: {}", trace_id))),
    }
}


//! HyperAssist - 超级个人助手
//! 
//! 本地优先的个人认知与执行中枢

#![cfg_attr(
    all(not(debug_assertions), target_os = "windows"),
    windows_subsystem = "windows"
)]

mod commands;
mod db;
mod crypto;
mod security;
mod policy;
mod search;
mod llm;
mod ai;
mod agent;
mod sync;
mod blob;
mod capture;
mod insight;
mod schedule;
mod error;
mod config;
mod http_api;
mod job;
mod intent;
mod skill;
mod session;
mod api;

// FSM 相关模块
mod conversation;
mod disambiguator;
mod intent_v2;
mod flow;
mod effects;
mod workspace;
mod trace;

// 最优美架构 - 单入口 + 强类型 Plan + 读写隔离
mod planner;

// 服务层 - 统一业务抽象
mod services;

use std::sync::Arc;
use tauri::{Manager, Emitter};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

/// 切换 AI Command 窗口显示状态
fn toggle_ai_command_window(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("ai-command") {
        if window.is_visible().unwrap_or(false) {
            let _ = window.hide();
            tracing::debug!("AI Command window hidden");
        } else {
            let _ = window.show();
            let _ = window.set_focus();
            // 发送事件通知前端聚焦输入框
            let _ = app.emit("ai-command-focus", ());
            tracing::debug!("AI Command window shown");
        }
    } else {
        tracing::warn!("AI Command window not found");
    }
}

/// 显示主窗口
fn show_main_window(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.set_focus();
    }
}

fn main() {
    // 初始化日志
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "hyper_assist=debug,tauri=info".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    tracing::info!("Starting HyperAssist...");

    let mut builder = tauri::Builder::default()
        // 插件
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_notification::init());

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            // 单实例：聚焦已有窗口
            show_main_window(app);
        }));
    }

    builder
        // 设置状态
        .setup(|app| {
            // 初始化数据库
            let app_data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&app_data_dir)?;
            
            let db_path = app_data_dir.join("hyper_assist.db");
            let db = db::Database::new(&db_path)?;
            
            // 创建数据库的 Arc 引用
            let db_arc = Arc::new(db::Database::new(&db_path)?);
            
            // 初始化 Job 管理器
            let job_manager = Arc::new(job::JobManager::new(Some(db_arc.clone())));
            app.manage(job_manager.clone());
            tracing::info!("Job Manager initialized");
            
            // 启动 HTTP API 服务器（后台任务）
            let db_for_http = db_arc.clone();
            let job_manager_for_http = job_manager.clone();
            std::thread::spawn(move || {
                let rt = tokio::runtime::Runtime::new().expect("Failed to create tokio runtime");
                rt.block_on(http_api::start_server(db_for_http, job_manager_for_http, 3721));
            });
            tracing::info!("HTTP API server starting on port 3721");
            
            app.manage(db);

            // 初始化配置
            let config = config::AppConfig::load(&app_data_dir)?;
            app.manage(config);
            
            // 初始化 Skill 系统
            let skill_state = commands::skill::SkillState::new();
            app.manage(skill_state);
            tracing::info!("Skill System initialized");
            
            // 初始化 FSM 系统
            let session_manager = Arc::new(session::SessionManager::with_db(db_arc.clone()));
            let workspace_state = Arc::new(workspace::WorkspaceState::new(db_arc.clone()));
            let effects_manager = Arc::new(
                effects::EffectsManager::new()
                    .with_workspace(workspace_state.clone())
            );
            let flow_manager = Arc::new(flow::FlowManager::new().with_db(db_arc.clone()));
            let trace_logger = Arc::new(trace::TraceLogger::new().with_db(db_arc.clone()));
            let orchestrator = Arc::new(conversation::Orchestrator::with_managers(
                session_manager.clone(),
                effects_manager.clone(),
                flow_manager.clone(),
            ));
            
            let fsm_state = commands::fsm::FsmState::new(
                orchestrator,
                effects_manager,
                flow_manager,
                trace_logger,
                session_manager,
            );
            app.manage(fsm_state);
            tracing::info!("FSM System initialized");
            
            // 注册全局快捷键
            setup_global_shortcuts(app)?;

            tracing::info!("HyperAssist initialized successfully");
            Ok(())
        })
        // 注册命令
        .invoke_handler(tauri::generate_handler![
            // Entry 命令
            commands::entry::get_entries,
            commands::entry::get_entry,
            commands::entry::create_entry,
            commands::entry::update_entry,
            commands::entry::delete_entry,
            // Task 命令
            commands::task::get_tasks,
            commands::task::get_task,
            commands::task::create_task,
            commands::task::update_task,
            commands::task::delete_task,
            commands::task::get_today_schedule,
            // Search 命令
            commands::search::search,
            // LLM 命令 (保留旧 API 兼容)
            commands::llm::chat_with_llm,
            commands::llm::check_llm_availability,
            // Job 命令 (新的异步 Job 系统)
            commands::job::submit_job,
            commands::job::get_job,
            commands::job::get_jobs,
            commands::job::cancel_job,
            commands::job::wait_for_job,
            commands::job::get_job_stats,
            commands::job::submit_llm_chat,
            commands::job::submit_search,
            commands::job::submit_compute_insights,
            commands::job::chat_with_llm_sync,
            // Security 命令
            commands::security::unlock_database,
            commands::security::lock_database,
            commands::security::check_policy,
            commands::security::get_audit_logs,
            commands::security::log_audit,
            // Settings 命令
            commands::system::get_settings,
            commands::system::save_settings,
            commands::system::get_insights,
            // Intent 命令 (AI OS)
            commands::intent::parse_intent,
            commands::intent::execute_intent,
            // AI Command 窗口命令
            commands::system::toggle_ai_command,
            commands::system::hide_ai_command,
            // Skill 系统命令
            commands::skill::recognize_skill,
            commands::skill::execute_skill,
            commands::skill::recognize_and_execute,
            commands::skill::list_skills,
            commands::skill::get_skill_detail,
            commands::skill::set_skill_enabled,
            commands::skill::generate_skill_prompt,
            commands::skill::get_skill_stats,
            // FSM 状态机命令
            commands::fsm::fsm_process,
            commands::fsm::fsm_get_state,
            commands::fsm::fsm_cancel_flow,
            commands::fsm::fsm_step_back,
            commands::fsm::fsm_confirm_effects,
            commands::fsm::fsm_get_audit_log,
            commands::fsm::fsm_trace_stats,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

/// 设置全局快捷键
fn setup_global_shortcuts(app: &tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let handle = app.handle().clone();
    
    // AI Command 快捷键: Super+Space (Win+Space)
    // 注意：Win+Space 在某些系统上可能被占用（如输入法切换）
    // 备选：Ctrl+Shift+Space
    let ai_command_shortcut = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::Space);
    
    // 尝试注册快捷键
    match app.global_shortcut().on_shortcut(ai_command_shortcut, move |_app, shortcut, event| {
        if event.state == ShortcutState::Pressed {
            tracing::debug!("Global shortcut pressed: {:?}", shortcut);
            toggle_ai_command_window(&handle);
        }
    }) {
        Ok(_) => {
            tracing::info!("Global shortcuts registered: Ctrl+Shift+Space for AI Command");
        }
        Err(e) => {
            tracing::warn!("Failed to register global shortcut: {}. AI Command can still be toggled via API.", e);
        }
    }
    
    Ok(())
}

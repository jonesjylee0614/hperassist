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
use tauri::{
    Manager, Emitter,
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};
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
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

/// 隐藏主窗口到托盘
fn hide_main_window(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.hide();
    }
}

/// 退出应用
fn quit_app(app: &tauri::AppHandle) {
    app.exit(0);
}

/// 设置系统托盘
fn setup_tray(app: &tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    // 创建托盘菜单项
    let show_item = MenuItem::with_id(app, "show", "显示主窗口", true, None::<&str>)?;
    let ai_command_item = MenuItem::with_id(app, "ai_command", "AI 命令 (Alt+Space)", true, None::<&str>)?;
    let separator = MenuItem::with_id(app, "separator", "─────────", false, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;
    
    // 创建托盘菜单
    let menu = Menu::with_items(app, &[&show_item, &ai_command_item, &separator, &quit_item])?;
    
    // 创建托盘图标
    let handle = app.handle().clone();
    let _tray = TrayIconBuilder::new()
        .icon(app.default_window_icon().unwrap().clone())
        .menu(&menu)
        .tooltip("HyperAssist - 超级个人助手")
        .on_menu_event(move |app, event| {
            match event.id.as_ref() {
                "show" => show_main_window(app),
                "ai_command" => toggle_ai_command_window(app),
                "quit" => quit_app(app),
                _ => {}
            }
        })
        .on_tray_icon_event(move |tray, event| {
            // 左键单击显示主窗口
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event {
                show_main_window(tray.app_handle());
            }
        })
        .build(app)?;
    
    tracing::info!("System tray initialized");
    Ok(())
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
            
            // 设置系统托盘
            setup_tray(app)?;
            
            // 设置窗口关闭事件 - 最小化到托盘而不是关闭
            if let Some(main_window) = app.get_webview_window("main") {
                let handle = app.handle().clone();
                main_window.on_window_event(move |event| {
                    if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                        // 阻止默认关闭行为，改为隐藏到托盘
                        api.prevent_close();
                        hide_main_window(&handle);
                        tracing::debug!("Main window minimized to tray");
                    }
                });
            }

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
            // 窗口控制命令
            commands::system::minimize_to_tray,
            commands::system::show_main_window,
            commands::system::quit_app,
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
    let global_shortcut = app.global_shortcut();
    
    // 主快捷键: Alt+Space
    let alt_space = Shortcut::new(Some(Modifiers::ALT), Code::Space);
    
    // 备用快捷键: Ctrl+Space (如果 Alt+Space 被占用)
    let ctrl_space = Shortcut::new(Some(Modifiers::CONTROL), Code::Space);
    
    // 另一个备用: Ctrl+Alt+Space
    let ctrl_alt_space = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::Space);
    
    let handle_clone = handle.clone();
    let shortcut_handler = move |_app: &tauri::AppHandle, shortcut: &Shortcut, event: tauri_plugin_global_shortcut::ShortcutEvent| {
        if event.state == ShortcutState::Pressed {
            tracing::debug!("Global shortcut pressed: {:?}", shortcut);
            toggle_ai_command_window(&handle_clone);
        }
    };
    
    // 尝试注册主快捷键 Alt+Space
    let mut registered = false;
    
    match global_shortcut.on_shortcut(alt_space.clone(), shortcut_handler.clone()) {
        Ok(_) => {
            tracing::info!("✅ Global shortcut registered: Alt+Space");
            registered = true;
        }
        Err(e) => {
            tracing::warn!("Failed to register Alt+Space: {}. Trying Ctrl+Space...", e);
        }
    }
    
    // 如果 Alt+Space 失败，尝试 Ctrl+Space
    if !registered {
        let handle_clone2 = handle.clone();
        match global_shortcut.on_shortcut(ctrl_space.clone(), move |_app, shortcut, event| {
            if event.state == ShortcutState::Pressed {
                tracing::debug!("Global shortcut pressed: {:?}", shortcut);
                toggle_ai_command_window(&handle_clone2);
            }
        }) {
            Ok(_) => {
                tracing::info!("✅ Global shortcut registered: Ctrl+Space (fallback)");
                registered = true;
            }
            Err(e) => {
                tracing::warn!("Failed to register Ctrl+Space: {}. Trying Ctrl+Alt+Space...", e);
            }
        }
    }
    
    // 如果都失败了，尝试 Ctrl+Alt+Space
    if !registered {
        let handle_clone3 = handle.clone();
        match global_shortcut.on_shortcut(ctrl_alt_space.clone(), move |_app, shortcut, event| {
            if event.state == ShortcutState::Pressed {
                tracing::debug!("Global shortcut pressed: {:?}", shortcut);
                toggle_ai_command_window(&handle_clone3);
            }
        }) {
            Ok(_) => {
                tracing::info!("✅ Global shortcut registered: Ctrl+Alt+Space (fallback)");
            }
            Err(e) => {
                tracing::error!("❌ Failed to register any global shortcut: {}. AI Command can only be toggled via tray menu.", e);
            }
        }
    }
    
    Ok(())
}

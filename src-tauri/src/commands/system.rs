//! 系统相关命令

use serde::{Deserialize, Serialize};
use tauri::{State, Manager, Emitter};
use crate::config::AppConfig;
use crate::error::AppResult;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InsightData {
    #[serde(rename = "totalEntries")]
    pub total_entries: i64,
    #[serde(rename = "totalTasks")]
    pub total_tasks: i64,
    #[serde(rename = "completedTasks")]
    pub completed_tasks: i64,
    #[serde(rename = "entriesByType")]
    pub entries_by_type: std::collections::HashMap<String, i64>,
    #[serde(rename = "recentTopics")]
    pub recent_topics: Vec<String>,
    pub patterns: Vec<String>,
    #[serde(rename = "weeklyStats")]
    pub weekly_stats: Vec<WeeklyStat>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WeeklyStat {
    pub date: String,
    pub count: i64,
}

#[tauri::command]
pub async fn get_settings(
    config: State<'_, AppConfig>,
) -> AppResult<AppConfig> {
    Ok((*config).clone())
}

#[tauri::command]
pub async fn save_settings(
    settings: AppConfig,
    app_handle: tauri::AppHandle,
) -> AppResult<()> {
    let app_data_dir = app_handle.path().app_data_dir()
        .map_err(|e: tauri::Error| crate::error::AppError::Internal(e.to_string()))?;
    settings.save(&app_data_dir)
}

#[tauri::command]
pub async fn get_insights() -> AppResult<InsightData> {
    // 返回模拟数据，实际应用中需要从数据库统计
    let mut entries_by_type = std::collections::HashMap::new();
    entries_by_type.insert("idea".to_string(), 45);
    entries_by_type.insert("task".to_string(), 38);
    entries_by_type.insert("diary".to_string(), 25);
    entries_by_type.insert("knowledge".to_string(), 15);
    entries_by_type.insert("emotion".to_string(), 5);

    Ok(InsightData {
        total_entries: 128,
        total_tasks: 45,
        completed_tasks: 32,
        entries_by_type,
        recent_topics: vec![
            "产品设计".to_string(),
            "技术架构".to_string(),
            "个人成长".to_string(),
            "AI 应用".to_string(),
        ],
        patterns: vec![
            "你在下午 3-5 点的创造力最强".to_string(),
            "本周比上周多记录了 23% 的想法".to_string(),
            "有 3 个任务已经逾期，建议优先处理".to_string(),
        ],
        weekly_stats: vec![
            WeeklyStat { date: "周一".to_string(), count: 12 },
            WeeklyStat { date: "周二".to_string(), count: 8 },
            WeeklyStat { date: "周三".to_string(), count: 15 },
            WeeklyStat { date: "周四".to_string(), count: 10 },
            WeeklyStat { date: "周五".to_string(), count: 18 },
            WeeklyStat { date: "周六".to_string(), count: 5 },
            WeeklyStat { date: "周日".to_string(), count: 7 },
        ],
    })
}

/// 切换 AI Command 窗口显示
#[tauri::command]
pub async fn toggle_ai_command(app_handle: tauri::AppHandle) -> AppResult<bool> {
    if let Some(window) = app_handle.get_webview_window("ai-command") {
        let is_visible = window.is_visible().unwrap_or(false);
        if is_visible {
            let _ = window.hide();
            Ok(false)
        } else {
            let _ = window.show();
            let _ = window.set_focus();
            let _ = app_handle.emit("ai-command-focus", ());
            Ok(true)
        }
    } else {
        Ok(false)
    }
}

/// 隐藏 AI Command 窗口
#[tauri::command]
pub async fn hide_ai_command(app_handle: tauri::AppHandle) -> AppResult<()> {
    if let Some(window) = app_handle.get_webview_window("ai-command") {
        let _ = window.hide();
    }
    Ok(())
}

/// 最小化主窗口到托盘
#[tauri::command]
pub async fn minimize_to_tray(app_handle: tauri::AppHandle) -> AppResult<()> {
    if let Some(window) = app_handle.get_webview_window("main") {
        let _ = window.hide();
    }
    Ok(())
}

/// 显示主窗口
#[tauri::command]
pub async fn show_main_window(app_handle: tauri::AppHandle) -> AppResult<()> {
    if let Some(window) = app_handle.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
    Ok(())
}

/// 退出应用
#[tauri::command]
pub async fn quit_app(app_handle: tauri::AppHandle) -> AppResult<()> {
    app_handle.exit(0);
    Ok(())
}


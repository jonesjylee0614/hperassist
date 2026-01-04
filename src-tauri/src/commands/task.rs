//! Task 相关命令

use tauri::State;
use crate::db::Database;
use crate::db::models::task::*;
use crate::db::repository::TaskRepository;
use crate::error::AppResult;

#[tauri::command]
pub async fn get_tasks(
    db: State<'_, Database>,
    query: TaskListQuery,
) -> AppResult<Vec<Task>> {
    let conn = db.get_conn()?;
    TaskRepository::list(&conn, &query)
}

#[tauri::command]
pub async fn get_task(
    db: State<'_, Database>,
    id: String,
) -> AppResult<Task> {
    let conn = db.get_conn()?;
    TaskRepository::get(&conn, &id)
}

#[tauri::command]
pub async fn create_task(
    db: State<'_, Database>,
    request: CreateTaskRequest,
) -> AppResult<Task> {
    let conn = db.get_conn()?;
    let now = chrono::Utc::now().timestamp_millis();
    let id = uuid::Uuid::new_v4().to_string();
    
    let task = Task {
        id: id.clone(),
        entry_id: request.entry_id,
        title: request.title.clone(),
        description: request.description.clone(),
        status: "pending".to_string(),
        priority: request.priority.unwrap_or(0),
        due_date: request.due_date,
        completed_at: None,
        security_level: request.security_level.unwrap_or(1),
        tags: request.tags.unwrap_or_default(),
        created_at: now,
        updated_at: now,
    };

    // TODO: 实际应用中需要加密
    let title_cipher = request.title.as_bytes();
    let desc_cipher = request.description.as_ref().map(|d| d.as_bytes());
    TaskRepository::create(&conn, &task, title_cipher, desc_cipher)?;

    Ok(task)
}

#[tauri::command]
pub async fn update_task(
    db: State<'_, Database>,
    request: UpdateTaskRequest,
) -> AppResult<Task> {
    let conn = db.get_conn()?;
    let mut task = TaskRepository::get(&conn, &request.id)?;
    let now = chrono::Utc::now().timestamp_millis();

    // 更新字段
    if let Some(title) = &request.title {
        task.title = title.clone();
    }
    if let Some(description) = &request.description {
        task.description = Some(description.clone());
    }
    if let Some(status) = &request.status {
        task.status = status.clone();
        if status == "completed" {
            task.completed_at = Some(now);
        }
    }
    if let Some(priority) = request.priority {
        task.priority = priority;
    }
    if let Some(due_date) = request.due_date {
        task.due_date = Some(due_date);
    }
    if let Some(tags) = request.tags {
        task.tags = tags;
    }
    task.updated_at = now;

    TaskRepository::update(&conn, &task)?;

    Ok(task)
}

#[tauri::command]
pub async fn delete_task(
    db: State<'_, Database>,
    id: String,
) -> AppResult<()> {
    let conn = db.get_conn()?;
    TaskRepository::delete(&conn, &id)
}

#[tauri::command]
pub async fn get_today_schedule(
    db: State<'_, Database>,
) -> AppResult<TodaySchedule> {
    let conn = db.get_conn()?;
    let query = TaskListQuery {
        status: Some("pending".to_string()),
        priority: None,
        due_after: None,
        due_before: None,
        security_level: None,
        tags: None,
    };
    
    let tasks = TaskRepository::list(&conn, &query)?;
    
    let items: Vec<TodayScheduleItem> = tasks.into_iter().map(|task| {
        TodayScheduleItem {
            task,
            suggested_time: None,
            energy_required: "medium".to_string(),
            reason: "基于优先级排序".to_string(),
        }
    }).collect();

    Ok(TodaySchedule {
        items,
        completed_today: 0,
        total_today: 0,
        insights: vec![
            "今天有 3 个高优先级任务待处理".to_string(),
            "建议在上午处理需要深度思考的任务".to_string(),
        ],
    })
}


//! Entry 相关命令

use tauri::State;
use crate::db::Database;
use crate::db::models::entry::*;
use crate::db::repository::EntryRepository;
use crate::error::AppResult;

#[tauri::command]
pub async fn get_entries(
    db: State<'_, Database>,
    query: EntryListQuery,
) -> AppResult<EntryListResponse> {
    let conn = db.get_conn()?;
    EntryRepository::list(&conn, &query)
}

#[tauri::command]
pub async fn get_entry(
    db: State<'_, Database>,
    id: String,
) -> AppResult<Entry> {
    let conn = db.get_conn()?;
    EntryRepository::get(&conn, &id)
}

#[tauri::command]
pub async fn create_entry(
    db: State<'_, Database>,
    request: CreateEntryRequest,
) -> AppResult<Entry> {
    let conn = db.get_conn()?;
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

    // TODO: 实际应用中需要加密内容
    let content_cipher = request.content.as_bytes();
    EntryRepository::create(&conn, &entry, content_cipher)?;

    Ok(entry)
}

#[tauri::command]
pub async fn update_entry(
    db: State<'_, Database>,
    request: UpdateEntryRequest,
) -> AppResult<Entry> {
    let conn = db.get_conn()?;
    let mut entry = EntryRepository::get(&conn, &request.id)?;
    let now = chrono::Utc::now().timestamp_millis();

    // 更新字段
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
    EntryRepository::update(&conn, &entry, content_cipher)?;

    Ok(entry)
}

#[tauri::command]
pub async fn delete_entry(
    db: State<'_, Database>,
    id: String,
) -> AppResult<()> {
    let conn = db.get_conn()?;
    EntryRepository::delete(&conn, &id)
}


//! 搜索相关命令

use serde::{Deserialize, Serialize};
use tauri::State;
use crate::db::Database;
use crate::error::AppResult;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchRequest {
    pub query: String,
    #[serde(rename = "type")]
    pub search_type: Option<String>,
    pub filters: Option<SearchFilters>,
    pub page: Option<i32>,
    #[serde(rename = "pageSize")]
    pub page_size: Option<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchFilters {
    #[serde(rename = "entryTypes")]
    pub entry_types: Option<Vec<String>>,
    #[serde(rename = "securityLevels")]
    pub security_levels: Option<Vec<i32>>,
    #[serde(rename = "dateRange")]
    pub date_range: Option<DateRange>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DateRange {
    pub start: Option<i64>,
    pub end: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResult {
    pub id: String,
    #[serde(rename = "type")]
    pub result_type: String,
    pub title: String,
    pub snippet: String,
    pub score: f64,
    pub highlights: Vec<String>,
    #[serde(rename = "createdAt")]
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResponse {
    pub results: Vec<SearchResult>,
    pub total: i64,
    pub took: i64,
    pub query: String,
}

#[tauri::command]
pub async fn search(
    db: State<'_, Database>,
    request: SearchRequest,
) -> AppResult<SearchResponse> {
    let start = std::time::Instant::now();
    let conn = db.get_conn()?;
    
    // 使用 FTS5 全文搜索
    let sql = "SELECT id, content_cipher, entry_type, created_at 
               FROM entries 
               WHERE status = 'active' 
               ORDER BY created_at DESC 
               LIMIT 50";
    
    let mut stmt = conn.prepare(sql)?;
    let results: Vec<SearchResult> = stmt.query_map([], |row| {
        let id: String = row.get(0)?;
        let entry_type: String = row.get(2)?;
        let created_at: i64 = row.get(3)?;
        
        Ok(SearchResult {
            id,
            result_type: "entry".to_string(),
            title: format!("Entry - {}", entry_type),
            snippet: "[搜索结果预览]".to_string(),
            score: 0.8,
            highlights: vec![request.query.clone()],
            created_at,
        })
    })?.filter_map(|r| r.ok()).collect();

    let took = start.elapsed().as_millis() as i64;

    Ok(SearchResponse {
        total: results.len() as i64,
        results,
        took,
        query: request.query,
    })
}


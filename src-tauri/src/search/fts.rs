//! FTS5 全文检索

use rusqlite::Connection;
use crate::error::AppResult;

pub struct FTSSearch;

impl FTSSearch {
    /// 执行全文搜索
    pub fn search(conn: &Connection, query: &str, limit: i32) -> AppResult<Vec<(String, f64)>> {
        let sql = "SELECT id, bm25(entries_fts) as score 
                   FROM entries_fts 
                   WHERE entries_fts MATCH ? 
                   ORDER BY score 
                   LIMIT ?";
        
        let mut stmt = conn.prepare(sql)?;
        let results: Vec<(String, f64)> = stmt.query_map([query, &limit.to_string()], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })?.filter_map(|r| r.ok()).collect();
        
        Ok(results)
    }

    /// 更新 FTS 索引
    pub fn index_entry(conn: &Connection, id: &str, content: &str) -> AppResult<()> {
        conn.execute(
            "INSERT OR REPLACE INTO entries_fts (rowid, content) VALUES (?, ?)",
            [id, content],
        )?;
        Ok(())
    }
}


//! Entry 数据访问层

use rusqlite::{Connection, params, Row};
use crate::db::models::entry::*;
use crate::error::{AppError, AppResult};

pub struct EntryRepository;

impl EntryRepository {
    /// 获取 Entry 列表
    pub fn list(conn: &Connection, query: &EntryListQuery) -> AppResult<EntryListResponse> {
        let page = query.page.unwrap_or(1);
        let page_size = query.page_size.unwrap_or(20);
        let offset = (page - 1) * page_size;

        let mut sql = String::from(
            "SELECT id, content_cipher, security_level, entry_type, status, 
                    created_at, updated_at, deleted_at, version 
             FROM entries WHERE status != 'deleted'"
        );
        let mut count_sql = String::from("SELECT COUNT(*) FROM entries WHERE status != 'deleted'");
        let mut filter_params: Vec<String> = Vec::new();

        // 添加过滤条件
        if let Some(ref entry_type) = query.entry_type {
            sql.push_str(" AND entry_type = ?");
            count_sql.push_str(" AND entry_type = ?");
            filter_params.push(entry_type.clone());
        }

        sql.push_str(" ORDER BY created_at DESC LIMIT ? OFFSET ?");

        // 构建查询参数
        let mut stmt = conn.prepare(&sql)?;
        let entries: Vec<Entry> = if filter_params.is_empty() {
            stmt.query_map(params![page_size as i32, offset as i32], |row| {
                Ok(Self::row_to_entry(row))
            })?.filter_map(|r| r.ok()).collect()
        } else {
            // 有过滤条件时，需要包含过滤参数
            stmt.query_map(params![filter_params[0].as_str(), page_size as i32, offset as i32], |row| {
                Ok(Self::row_to_entry(row))
            })?.filter_map(|r| r.ok()).collect()
        };

        // 获取总数 - 同样需要处理过滤条件
        let total: i64 = if filter_params.is_empty() {
            conn.query_row(&count_sql, [], |row| row.get(0))?
        } else {
            conn.query_row(&count_sql, params![filter_params[0].as_str()], |row| row.get(0))?
        };

        Ok(EntryListResponse {
            entries,
            total,
            page,
            page_size,
            has_more: (page as i64 * page_size as i64) < total,
        })
    }

    /// 获取单个 Entry
    pub fn get(conn: &Connection, id: &str) -> AppResult<Entry> {
        let mut stmt = conn.prepare(
            "SELECT id, content_cipher, security_level, entry_type, status, 
                    created_at, updated_at, deleted_at, version 
             FROM entries WHERE id = ?"
        )?;

        stmt.query_row(params![id], |row| Ok(Self::row_to_entry(row)))
            .map_err(|_| AppError::NotFound(format!("Entry not found: {}", id)))
    }

    /// 创建 Entry
    pub fn create(conn: &Connection, entry: &Entry, content_cipher: &[u8]) -> AppResult<()> {
        conn.execute(
            "INSERT INTO entries (id, content_cipher, security_level, entry_type, status, 
                                  created_at, updated_at, version) 
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            params![
                entry.id,
                content_cipher,
                entry.security_level as i32,
                entry.entry_type,
                entry.status,
                entry.created_at,
                entry.updated_at,
                entry.version,
            ],
        )?;
        Ok(())
    }

    /// 更新 Entry
    pub fn update(conn: &Connection, entry: &Entry, content_cipher: Option<&[u8]>) -> AppResult<()> {
        if let Some(cipher) = content_cipher {
            conn.execute(
                "UPDATE entries SET content_cipher = ?, security_level = ?, entry_type = ?, 
                                    status = ?, updated_at = ?, version = version + 1 
                 WHERE id = ?",
                params![
                    cipher,
                    entry.security_level as i32,
                    entry.entry_type,
                    entry.status,
                    entry.updated_at,
                    entry.id,
                ],
            )?;
        } else {
            conn.execute(
                "UPDATE entries SET security_level = ?, entry_type = ?, status = ?, 
                                    updated_at = ?, version = version + 1 
                 WHERE id = ?",
                params![
                    entry.security_level as i32,
                    entry.entry_type,
                    entry.status,
                    entry.updated_at,
                    entry.id,
                ],
            )?;
        }
        Ok(())
    }

    /// 删除 Entry（软删除）
    pub fn delete(conn: &Connection, id: &str) -> AppResult<()> {
        let now = chrono::Utc::now().timestamp_millis();
        conn.execute(
            "UPDATE entries SET status = 'deleted', deleted_at = ?, updated_at = ? WHERE id = ?",
            params![now, now, id],
        )?;
        Ok(())
    }

    fn row_to_entry(row: &Row) -> Entry {
        // 从 content_cipher (BLOB) 读取内容
        // 目前使用明文存储，后续实现加密时需要在这里添加解密逻辑
        let content_cipher: Vec<u8> = row.get(1).unwrap_or_default();
        let content = String::from_utf8(content_cipher).unwrap_or_else(|_| String::from("[解析失败]"));
        
        Entry {
            id: row.get(0).unwrap_or_default(),
            content,
            security_level: row.get::<_, i32>(2).unwrap_or(1) as u8,
            entry_type: row.get(3).unwrap_or_default(),
            status: row.get(4).unwrap_or_default(),
            created_at: row.get(5).unwrap_or_default(),
            updated_at: row.get(6).unwrap_or_default(),
            deleted_at: row.get(7).ok(),
            version: row.get(8).unwrap_or(1),
        }
    }
}


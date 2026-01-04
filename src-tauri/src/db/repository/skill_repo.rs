//! Skill 仓库 - 数据库 CRUD 操作

use rusqlite::{params, Connection};
use crate::db::models::skill::*;
use crate::error::{AppError, AppResult};

/// Skill 仓库
pub struct SkillRepository;

impl SkillRepository {
    /// 创建 Skill
    pub fn create(conn: &Connection, req: &CreateSkillRequest) -> AppResult<SkillRecord> {
        let now = chrono::Utc::now().timestamp();
        let version = req.version.as_deref().unwrap_or("1.0.0");
        
        let tags_json = req.tags
            .as_ref()
            .map(|t| serde_json::to_string(t).unwrap_or_default());
        let aliases_json = req.aliases
            .as_ref()
            .map(|a| serde_json::to_string(a).unwrap_or_default());
        let examples_json = req.examples
            .as_ref()
            .map(|e| serde_json::to_string(e).unwrap_or_default());
        let capabilities_json = req.capabilities
            .as_ref()
            .map(|c| serde_json::to_string(c).unwrap_or_default());
        let args_schema_json = serde_json::to_string(&req.args_schema).unwrap_or_default();
        let result_schema_json = req.result_schema
            .as_ref()
            .map(|r| serde_json::to_string(r).unwrap_or_default());
        
        conn.execute(
            r#"
            INSERT INTO skills (
                id, version, name, description_short, description_long,
                args_schema, result_schema, tags, aliases, examples,
                risk_level, idempotent, side_effect, capabilities,
                source_type, source_server_id, source_endpoint,
                timeout_ms, max_retries, enabled, deprecated,
                created_at, updated_at
            ) VALUES (
                ?1, ?2, ?3, ?4, ?5,
                ?6, ?7, ?8, ?9, ?10,
                ?11, ?12, ?13, ?14,
                ?15, ?16, ?17,
                ?18, ?19, 1, 0,
                ?20, ?20
            )
            "#,
            params![
                req.id,
                version,
                req.name,
                req.description_short,
                req.description_long,
                args_schema_json,
                result_schema_json,
                tags_json,
                aliases_json,
                examples_json,
                req.risk_level.unwrap_or(0),
                req.idempotent.unwrap_or(true) as i32,
                req.side_effect.unwrap_or(false) as i32,
                capabilities_json,
                req.source_type,
                req.source_server_id,
                req.source_endpoint,
                req.timeout_ms.unwrap_or(30000),
                req.max_retries.unwrap_or(2),
                now,
            ],
        )?;
        
        Self::get_by_id(conn, &req.id)?
            .ok_or_else(|| AppError::NotFound("Skill not found after creation".to_string()))
    }
    
    /// 根据 ID 获取 Skill
    pub fn get_by_id(conn: &Connection, id: &str) -> AppResult<Option<SkillRecord>> {
        let result = conn.query_row(
            r#"
            SELECT 
                id, version, schema_hash, name, description_short, description_long,
                args_schema, result_schema, tags, aliases, examples,
                risk_level, idempotent, side_effect, capabilities,
                source_type, source_server_id, source_endpoint,
                timeout_ms, max_retries, enabled, deprecated, replaced_by,
                created_at, updated_at
            FROM skills WHERE id = ?
            "#,
            params![id],
            |row| Ok(Self::row_to_record(row)),
        );
        
        match result {
            Ok(record) => Ok(Some(record)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(AppError::Database(e)),
        }
    }
    
    /// 查询 Skills
    pub fn query(conn: &Connection, query: &SkillQuery) -> AppResult<Vec<SkillRecord>> {
        let mut sql = String::from(
            r#"
            SELECT 
                id, version, schema_hash, name, description_short, description_long,
                args_schema, result_schema, tags, aliases, examples,
                risk_level, idempotent, side_effect, capabilities,
                source_type, source_server_id, source_endpoint,
                timeout_ms, max_retries, enabled, deprecated, replaced_by,
                created_at, updated_at
            FROM skills WHERE 1=1
            "#
        );
        
        let mut params_vec: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();
        
        if let Some(source_type) = &query.source_type {
            sql.push_str(" AND source_type = ?");
            params_vec.push(Box::new(source_type.clone()));
        }
        
        if let Some(enabled) = query.enabled {
            sql.push_str(" AND enabled = ?");
            params_vec.push(Box::new(enabled as i32));
        }
        
        if let Some(risk_level) = query.risk_level {
            sql.push_str(" AND risk_level = ?");
            params_vec.push(Box::new(risk_level));
        }
        
        sql.push_str(" ORDER BY updated_at DESC");
        
        if let Some(limit) = query.limit {
            sql.push_str(&format!(" LIMIT {}", limit));
        }
        
        if let Some(offset) = query.offset {
            sql.push_str(&format!(" OFFSET {}", offset));
        }
        
        let params_refs: Vec<&dyn rusqlite::ToSql> = params_vec.iter().map(|p| p.as_ref()).collect();
        
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map(params_refs.as_slice(), |row| {
            Ok(Self::row_to_record(row))
        })?;
        
        let mut records = Vec::new();
        for row in rows {
            records.push(row?);
        }
        
        Ok(records)
    }
    
    /// 获取所有启用的 Skills
    pub fn list_enabled(conn: &Connection) -> AppResult<Vec<SkillRecord>> {
        Self::query(conn, &SkillQuery {
            enabled: Some(true),
            ..Default::default()
        })
    }
    
    /// 按来源类型获取 Skills
    pub fn list_by_source(conn: &Connection, source_type: &str) -> AppResult<Vec<SkillRecord>> {
        Self::query(conn, &SkillQuery {
            source_type: Some(source_type.to_string()),
            enabled: Some(true),
            ..Default::default()
        })
    }
    
    /// 更新 Skill
    pub fn update(conn: &Connection, id: &str, req: &UpdateSkillRequest) -> AppResult<Option<SkillRecord>> {
        let now = chrono::Utc::now().timestamp();
        let mut updates = Vec::new();
        let mut params_vec: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();
        
        if let Some(name) = &req.name {
            updates.push("name = ?");
            params_vec.push(Box::new(name.clone()));
        }
        if let Some(description_short) = &req.description_short {
            updates.push("description_short = ?");
            params_vec.push(Box::new(description_short.clone()));
        }
        if let Some(description_long) = &req.description_long {
            updates.push("description_long = ?");
            params_vec.push(Box::new(description_long.clone()));
        }
        if let Some(args_schema) = &req.args_schema {
            updates.push("args_schema = ?");
            params_vec.push(Box::new(serde_json::to_string(args_schema).unwrap_or_default()));
        }
        if let Some(result_schema) = &req.result_schema {
            updates.push("result_schema = ?");
            params_vec.push(Box::new(serde_json::to_string(result_schema).unwrap_or_default()));
        }
        if let Some(tags) = &req.tags {
            updates.push("tags = ?");
            params_vec.push(Box::new(serde_json::to_string(tags).unwrap_or_default()));
        }
        if let Some(aliases) = &req.aliases {
            updates.push("aliases = ?");
            params_vec.push(Box::new(serde_json::to_string(aliases).unwrap_or_default()));
        }
        if let Some(examples) = &req.examples {
            updates.push("examples = ?");
            params_vec.push(Box::new(serde_json::to_string(examples).unwrap_or_default()));
        }
        if let Some(risk_level) = req.risk_level {
            updates.push("risk_level = ?");
            params_vec.push(Box::new(risk_level));
        }
        if let Some(idempotent) = req.idempotent {
            updates.push("idempotent = ?");
            params_vec.push(Box::new(idempotent as i32));
        }
        if let Some(side_effect) = req.side_effect {
            updates.push("side_effect = ?");
            params_vec.push(Box::new(side_effect as i32));
        }
        if let Some(capabilities) = &req.capabilities {
            updates.push("capabilities = ?");
            params_vec.push(Box::new(serde_json::to_string(capabilities).unwrap_or_default()));
        }
        if let Some(timeout_ms) = req.timeout_ms {
            updates.push("timeout_ms = ?");
            params_vec.push(Box::new(timeout_ms));
        }
        if let Some(max_retries) = req.max_retries {
            updates.push("max_retries = ?");
            params_vec.push(Box::new(max_retries));
        }
        if let Some(enabled) = req.enabled {
            updates.push("enabled = ?");
            params_vec.push(Box::new(enabled as i32));
        }
        if let Some(deprecated) = req.deprecated {
            updates.push("deprecated = ?");
            params_vec.push(Box::new(deprecated as i32));
        }
        if let Some(replaced_by) = &req.replaced_by {
            updates.push("replaced_by = ?");
            params_vec.push(Box::new(replaced_by.clone()));
        }
        
        if updates.is_empty() {
            return Self::get_by_id(conn, id);
        }
        
        updates.push("updated_at = ?");
        params_vec.push(Box::new(now));
        
        let sql = format!(
            "UPDATE skills SET {} WHERE id = ?",
            updates.join(", ")
        );
        params_vec.push(Box::new(id.to_string()));
        
        let params_refs: Vec<&dyn rusqlite::ToSql> = params_vec.iter().map(|p| p.as_ref()).collect();
        conn.execute(&sql, params_refs.as_slice())?;
        
        Self::get_by_id(conn, id)
    }
    
    /// 删除 Skill
    pub fn delete(conn: &Connection, id: &str) -> AppResult<bool> {
        let affected = conn.execute("DELETE FROM skills WHERE id = ?", params![id])?;
        Ok(affected > 0)
    }
    
    /// 启用/禁用 Skill
    pub fn set_enabled(conn: &Connection, id: &str, enabled: bool) -> AppResult<bool> {
        let now = chrono::Utc::now().timestamp();
        let affected = conn.execute(
            "UPDATE skills SET enabled = ?, updated_at = ? WHERE id = ?",
            params![enabled as i32, now, id],
        )?;
        Ok(affected > 0)
    }
    
    /// 批量插入或更新（用于 MCP 同步）
    pub fn upsert_batch(conn: &Connection, records: &[CreateSkillRequest]) -> AppResult<usize> {
        let mut count = 0;
        for req in records {
            // 检查是否存在
            if Self::get_by_id(conn, &req.id)?.is_some() {
                // 更新
                Self::update(conn, &req.id, &UpdateSkillRequest {
                    name: Some(req.name.clone()),
                    description_short: Some(req.description_short.clone()),
                    description_long: req.description_long.clone(),
                    args_schema: Some(req.args_schema.clone()),
                    result_schema: req.result_schema.clone(),
                    tags: req.tags.clone(),
                    aliases: req.aliases.clone(),
                    examples: req.examples.clone(),
                    risk_level: req.risk_level,
                    idempotent: req.idempotent,
                    side_effect: req.side_effect,
                    capabilities: req.capabilities.clone(),
                    timeout_ms: req.timeout_ms,
                    max_retries: req.max_retries,
                    ..Default::default()
                })?;
            } else {
                // 插入
                Self::create(conn, req)?;
            }
            count += 1;
        }
        Ok(count)
    }
    
    /// 删除某来源的所有 Skills（用于 MCP 断开时）
    pub fn delete_by_source(conn: &Connection, source_type: &str, source_server_id: Option<&str>) -> AppResult<usize> {
        let affected = if let Some(server_id) = source_server_id {
            conn.execute(
                "DELETE FROM skills WHERE source_type = ? AND source_server_id = ?",
                params![source_type, server_id],
            )?
        } else {
            conn.execute(
                "DELETE FROM skills WHERE source_type = ?",
                params![source_type],
            )?
        };
        Ok(affected)
    }
    
    /// 统计信息
    pub fn stats(conn: &Connection) -> AppResult<SkillStats> {
        let total: i64 = conn.query_row(
            "SELECT COUNT(*) FROM skills",
            [],
            |row| row.get(0),
        )?;
        
        let enabled: i64 = conn.query_row(
            "SELECT COUNT(*) FROM skills WHERE enabled = 1",
            [],
            |row| row.get(0),
        )?;
        
        let builtin: i64 = conn.query_row(
            "SELECT COUNT(*) FROM skills WHERE source_type = 'builtin'",
            [],
            |row| row.get(0),
        )?;
        
        let mcp: i64 = conn.query_row(
            "SELECT COUNT(*) FROM skills WHERE source_type = 'mcp'",
            [],
            |row| row.get(0),
        )?;
        
        let plugin: i64 = conn.query_row(
            "SELECT COUNT(*) FROM skills WHERE source_type = 'plugin'",
            [],
            |row| row.get(0),
        )?;
        
        Ok(SkillStats {
            total: total as usize,
            enabled: enabled as usize,
            builtin: builtin as usize,
            mcp: mcp as usize,
            plugin: plugin as usize,
        })
    }
    
    /// 从行转换为记录
    fn row_to_record(row: &rusqlite::Row) -> SkillRecord {
        SkillRecord {
            id: row.get(0).unwrap_or_default(),
            version: row.get(1).unwrap_or_default(),
            schema_hash: row.get(2).ok(),
            name: row.get(3).unwrap_or_default(),
            description_short: row.get(4).unwrap_or_default(),
            description_long: row.get(5).ok(),
            args_schema: row.get(6).unwrap_or_default(),
            result_schema: row.get(7).ok(),
            tags: row.get(8).ok(),
            aliases: row.get(9).ok(),
            examples: row.get(10).ok(),
            risk_level: row.get(11).unwrap_or(0),
            idempotent: row.get::<_, i32>(12).unwrap_or(1) != 0,
            side_effect: row.get::<_, i32>(13).unwrap_or(0) != 0,
            capabilities: row.get(14).ok(),
            source_type: row.get(15).unwrap_or_default(),
            source_server_id: row.get(16).ok(),
            source_endpoint: row.get(17).ok(),
            timeout_ms: row.get(18).unwrap_or(30000),
            max_retries: row.get(19).unwrap_or(2),
            enabled: row.get::<_, i32>(20).unwrap_or(1) != 0,
            deprecated: row.get::<_, i32>(21).unwrap_or(0) != 0,
            replaced_by: row.get(22).ok(),
            created_at: row.get(23).unwrap_or(0),
            updated_at: row.get(24).unwrap_or(0),
        }
    }
}

/// Skill 统计信息
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SkillStats {
    pub total: usize,
    pub enabled: usize,
    pub builtin: usize,
    pub mcp: usize,
    pub plugin: usize,
}


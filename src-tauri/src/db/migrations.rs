//! 数据库迁移

use rusqlite::{Connection, params};
use crate::error::AppResult;

/// 运行所有迁移
pub fn run(conn: &Connection) -> AppResult<()> {
    let migrations: Vec<(&str, &str)> = vec![
        ("001_initial", include_str!("migrations/001_initial.sql")),
        ("002_skills_table", include_str!("migrations/002_skills_table.sql")),
        ("003_sessions_table", include_str!("migrations/003_sessions_table.sql")),
        ("004_flows_table", include_str!("migrations/004_flows_table.sql")),
    ];

    for (name, sql) in migrations {
        // 检查是否已应用
        let applied: bool = conn.query_row(
            "SELECT COUNT(*) > 0 FROM migrations WHERE name = ?",
            params![name],
            |row| row.get(0),
        ).unwrap_or(false);

        if !applied {
            tracing::info!("Applying migration: {}", name);
            conn.execute_batch(sql)?;
            
            // 记录迁移
            conn.execute(
                "INSERT INTO migrations (name, applied_at) VALUES (?, ?)",
                params![name, chrono::Utc::now().timestamp()],
            )?;
        }
    }

    Ok(())
}


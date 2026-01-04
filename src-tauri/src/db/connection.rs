//! SQLCipher 数据库连接管理

use rusqlite::Connection;
use std::path::Path;
use std::sync::{Arc, Mutex};
use crate::error::{AppError, AppResult};

pub struct Database {
    conn: Arc<Mutex<Connection>>,
    is_unlocked: Arc<Mutex<bool>>,
}

impl Database {
    pub fn new(path: &Path) -> AppResult<Self> {
        let conn = Connection::open(path)?;
        
        // 配置 SQLite
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA foreign_keys = ON;
             PRAGMA busy_timeout = 5000;"
        )?;

        let db = Self {
            conn: Arc::new(Mutex::new(conn)),
            is_unlocked: Arc::new(Mutex::new(false)),
        };

        // 运行迁移
        db.run_migrations()?;

        Ok(db)
    }

    /// 使用密码解锁数据库
    pub fn unlock(&self, password: &str) -> AppResult<()> {
        let conn = self.conn.lock().map_err(|e| AppError::Internal(e.to_string()))?;
        
        // SQLCipher 密钥设置
        conn.execute_batch(&format!("PRAGMA key = '{}';", password))?;
        
        // 验证密钥是否正确
        conn.execute_batch("SELECT count(*) FROM sqlite_master;")?;
        
        let mut unlocked = self.is_unlocked.lock().map_err(|e| AppError::Internal(e.to_string()))?;
        *unlocked = true;
        
        Ok(())
    }

    /// 锁定数据库
    pub fn lock(&self) -> AppResult<()> {
        let mut unlocked = self.is_unlocked.lock().map_err(|e| AppError::Internal(e.to_string()))?;
        *unlocked = false;
        Ok(())
    }

    /// 检查数据库是否已解锁
    pub fn is_unlocked(&self) -> bool {
        self.is_unlocked.lock().map(|u| *u).unwrap_or(false)
    }

    /// 获取数据库连接
    pub fn get_conn(&self) -> AppResult<std::sync::MutexGuard<'_, Connection>> {
        self.conn.lock().map_err(|e| AppError::Internal(e.to_string()))
    }

    /// 运行数据库迁移
    fn run_migrations(&self) -> AppResult<()> {
        let conn = self.conn.lock().map_err(|e| AppError::Internal(e.to_string()))?;
        
        // 创建迁移表
        conn.execute(
            "CREATE TABLE IF NOT EXISTS migrations (
                id INTEGER PRIMARY KEY,
                name TEXT NOT NULL,
                applied_at INTEGER NOT NULL
            )",
            [],
        )?;

        // 运行迁移
        super::migrations::run(&conn)?;

        Ok(())
    }
}

// 允许在线程间共享
unsafe impl Send for Database {}
unsafe impl Sync for Database {}


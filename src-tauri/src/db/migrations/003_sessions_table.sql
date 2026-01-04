-- 会话表：支持多轮对话

CREATE TABLE IF NOT EXISTS sessions (
    id TEXT PRIMARY KEY,
    user_id TEXT,
    messages TEXT NOT NULL DEFAULT '[]',      -- JSON: 对话历史
    list_context TEXT,                        -- JSON: 列表上下文
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    expires_at INTEGER NOT NULL
);

-- 索引：按更新时间查询（用于清理）
CREATE INDEX IF NOT EXISTS idx_sessions_updated_at ON sessions(updated_at DESC);

-- 索引：按过期时间查询（用于清理）
CREATE INDEX IF NOT EXISTS idx_sessions_expires_at ON sessions(expires_at);

-- 索引：按用户 ID 查询
CREATE INDEX IF NOT EXISTS idx_sessions_user_id ON sessions(user_id);


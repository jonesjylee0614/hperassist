-- 初始数据库结构

-- entries: 原始输入（密文存储）
CREATE TABLE IF NOT EXISTS entries (
    id TEXT PRIMARY KEY,
    content_cipher BLOB NOT NULL,
    security_level INTEGER NOT NULL DEFAULT 1,
    entry_type TEXT DEFAULT 'unknown',
    status TEXT DEFAULT 'active',
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    deleted_at INTEGER,
    version INTEGER DEFAULT 1
);

CREATE INDEX IF NOT EXISTS idx_entries_created_at ON entries(created_at DESC);
CREATE INDEX IF NOT EXISTS idx_entries_type ON entries(entry_type);
CREATE INDEX IF NOT EXISTS idx_entries_security_level ON entries(security_level);
CREATE INDEX IF NOT EXISTS idx_entries_status ON entries(status);

-- derived: AI派生数据（可重算）
CREATE TABLE IF NOT EXISTS derived (
    id TEXT PRIMARY KEY,
    entry_id TEXT NOT NULL,
    derive_type TEXT NOT NULL,
    content_cipher BLOB,
    embedding BLOB,
    created_at INTEGER NOT NULL,
    FOREIGN KEY (entry_id) REFERENCES entries(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_derived_entry_id ON derived(entry_id);
CREATE INDEX IF NOT EXISTS idx_derived_type ON derived(derive_type);

-- tasks: 任务状态（强一致）
CREATE TABLE IF NOT EXISTS tasks (
    id TEXT PRIMARY KEY,
    entry_id TEXT,
    title_cipher BLOB NOT NULL,
    description_cipher BLOB,
    status TEXT DEFAULT 'pending',
    priority INTEGER DEFAULT 0,
    due_date INTEGER,
    completed_at INTEGER,
    security_level INTEGER NOT NULL DEFAULT 1,
    tags TEXT,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    FOREIGN KEY (entry_id) REFERENCES entries(id) ON DELETE SET NULL
);

CREATE INDEX IF NOT EXISTS idx_tasks_status ON tasks(status);
CREATE INDEX IF NOT EXISTS idx_tasks_due_date ON tasks(due_date);
CREATE INDEX IF NOT EXISTS idx_tasks_priority ON tasks(priority);

-- links: 弱关系
CREATE TABLE IF NOT EXISTS links (
    id TEXT PRIMARY KEY,
    source_id TEXT NOT NULL,
    target_id TEXT NOT NULL,
    link_type TEXT,
    strength REAL DEFAULT 1.0,
    created_at INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_links_source ON links(source_id);
CREATE INDEX IF NOT EXISTS idx_links_target ON links(target_id);

-- audit_log: 审计日志（不可缺）
CREATE TABLE IF NOT EXISTS audit_log (
    id TEXT PRIMARY KEY,
    action TEXT NOT NULL,
    target_id TEXT,
    target_type TEXT,
    security_level INTEGER,
    decision TEXT NOT NULL,
    reason_code TEXT,
    context_hash TEXT,
    created_at INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_audit_log_created_at ON audit_log(created_at DESC);
CREATE INDEX IF NOT EXISTS idx_audit_log_action ON audit_log(action);

-- oplog: 同步日志（E2EE payload）
CREATE TABLE IF NOT EXISTS oplog (
    id TEXT PRIMARY KEY,
    seq INTEGER NOT NULL,
    operation TEXT NOT NULL,
    object_type TEXT NOT NULL,
    object_id TEXT NOT NULL,
    payload_cipher BLOB NOT NULL,
    device_id TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    synced_at INTEGER
);

CREATE INDEX IF NOT EXISTS idx_oplog_seq ON oplog(seq);
CREATE INDEX IF NOT EXISTS idx_oplog_synced ON oplog(synced_at);

-- blobs: 附件元数据
CREATE TABLE IF NOT EXISTS blobs (
    hash TEXT PRIMARY KEY,
    mime_type TEXT NOT NULL,
    size INTEGER NOT NULL,
    security_level INTEGER NOT NULL DEFAULT 1,
    encrypted INTEGER DEFAULT 0,
    created_at INTEGER NOT NULL
);

-- 全文搜索索引
CREATE VIRTUAL TABLE IF NOT EXISTS entries_fts USING fts5(
    content,
    content_rowid=id,
    tokenize='unicode61'
);

-- 设置表
CREATE TABLE IF NOT EXISTS settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL,
    updated_at INTEGER NOT NULL
);


-- Skills 表 - 存储动态技能定义
-- 用于 AI OS Skill 系统，支持 MCP 和插件技能的持久化

CREATE TABLE IF NOT EXISTS skills (
    id TEXT PRIMARY KEY,                    -- skill_id (如 "mcp.github.create_issue")
    version TEXT NOT NULL DEFAULT '1.0.0',
    schema_hash TEXT,                       -- 参数 schema 的 hash
    
    -- 显示信息
    name TEXT NOT NULL,
    description_short TEXT NOT NULL,
    description_long TEXT,
    
    -- 参数定义 (JSON Schema)
    args_schema TEXT NOT NULL DEFAULT '{}', -- JSON
    result_schema TEXT,                     -- JSON
    
    -- 元数据
    tags TEXT,                              -- JSON array
    aliases TEXT,                           -- JSON array  
    examples TEXT,                          -- JSON array of SkillExample
    
    -- 安全与治理
    risk_level INTEGER NOT NULL DEFAULT 0,  -- 0=R0, 1=R1, 2=R2, 3=R3
    idempotent INTEGER NOT NULL DEFAULT 1,  -- 0=false, 1=true
    side_effect INTEGER NOT NULL DEFAULT 0, -- 0=false, 1=true
    
    -- 能力特性 (JSON)
    capabilities TEXT DEFAULT '{}',
    
    -- 来源
    source_type TEXT NOT NULL,              -- builtin / mcp / plugin
    source_server_id TEXT,                  -- MCP server id
    source_endpoint TEXT,                   -- MCP endpoint / plugin path
    
    -- 执行配置
    timeout_ms INTEGER NOT NULL DEFAULT 30000,
    max_retries INTEGER NOT NULL DEFAULT 2,
    
    -- 生命周期
    enabled INTEGER NOT NULL DEFAULT 1,
    deprecated INTEGER NOT NULL DEFAULT 0,
    replaced_by TEXT,
    
    -- 时间戳
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

-- 索引
CREATE INDEX IF NOT EXISTS idx_skills_source ON skills(source_type);
CREATE INDEX IF NOT EXISTS idx_skills_enabled ON skills(enabled);
CREATE INDEX IF NOT EXISTS idx_skills_risk_level ON skills(risk_level);
CREATE INDEX IF NOT EXISTS idx_skills_updated ON skills(updated_at DESC);

-- 复合索引：按来源和启用状态查询
CREATE INDEX IF NOT EXISTS idx_skills_source_enabled ON skills(source_type, enabled);


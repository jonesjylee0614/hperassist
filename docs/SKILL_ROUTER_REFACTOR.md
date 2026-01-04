# Skill Router 重构计划

> 版本: 1.0  
> 创建: 2026-01-04  
> 状态: ✅ **已完成**

## 1. 背景与目标

### 1.1 当前问题

当前的意图识别系统 (`parser.rs`) 采用硬编码规则匹配：

```
用户输入 → parser.rs(规则匹配) → router.rs(硬编码handler) → 执行
```

**问题**：
- 每次新增能力，都要修改 `parser.rs` 的规则
- 表达空间无限，规则匹配容易遗漏或误判
- 无法动态增减技能
- MCP Skills 无法自动纳入路由

### 1.2 目标架构

```
用户输入 → SkillRouter(检索+决策) → SkillExecutor(执行)
              ↓
         SkillRegistry (内存)
              ↓
    ┌─────────┴─────────┐
    │                   │
内置Skills           动态Skills
(代码注册)           (DB存储)
```

**目标**：
- 新增 Skill 只需**注册**，无需修改路由代码
- 通过 examples + 语义检索自动匹配用户意图
- 支持 MCP Skills 动态注册
- 副作用门控，防止误操作

---

## 2. 核心模块设计

### 2.1 SkillRouter（新增）

```rust
/// 技能路由器 - 两阶段路由
pub struct SkillRouter {
    registry: Arc<RwLock<SkillRegistry>>,
    llm_client: Arc<dyn LLMClient>,
    config: RouterConfig,
}

impl SkillRouter {
    /// 路由用户输入到具体技能
    pub async fn route(&self, input: &str, context: &ChatContext) -> RouteResult {
        // Phase 1: 候选检索
        let candidates = self.retrieve_candidates(input).await?;
        
        // Phase 2: LLM 精排 + 参数提取
        let decision = self.select_and_extract(input, &candidates).await?;
        
        // Phase 3: 副作用门控
        self.apply_guardrails(decision)
    }
    
    /// 候选检索（基于 examples + tags + aliases）
    async fn retrieve_candidates(&self, input: &str) -> Vec<SkillCandidate>;
    
    /// LLM 精排 + 参数提取
    async fn select_and_extract(&self, input: &str, candidates: &[SkillCandidate]) -> RouteDecision;
    
    /// 副作用门控
    fn apply_guardrails(&self, decision: RouteDecision) -> RouteResult;
}
```

### 2.2 RouteDecision（路由决策）

```rust
/// 路由决策
pub enum RouteDecision {
    /// 执行技能
    Execute {
        skill_id: String,
        arguments: serde_json::Value,
        confidence: f32,
    },
    
    /// 需要澄清（多个候选相似度接近）
    Clarify {
        options: Vec<ClarifyOption>,
        original_input: String,
    },
    
    /// 普通对话（无匹配技能）
    Chat {
        message: String,
    },
}

/// 澄清选项
pub struct ClarifyOption {
    pub skill_id: String,
    pub skill_name: String,
    pub description: String,
    pub example: String,
}
```

### 2.3 数据库 Schema（skills 表）

```sql
CREATE TABLE skills (
    id TEXT PRIMARY KEY,                    -- skill_id (如 "mcp.github.create_issue")
    version TEXT NOT NULL DEFAULT '1.0.0',
    name TEXT NOT NULL,
    description_short TEXT NOT NULL,
    description_long TEXT,
    
    -- 参数定义 (JSON Schema)
    args_schema TEXT NOT NULL,              -- JSON
    result_schema TEXT,                     -- JSON
    
    -- 元数据
    tags TEXT,                              -- JSON array
    aliases TEXT,                           -- JSON array  
    examples TEXT,                          -- JSON array of SkillExample
    
    -- 安全
    risk_level INTEGER NOT NULL DEFAULT 0,  -- 0=R0, 1=R1, 2=R2, 3=R3
    idempotent INTEGER NOT NULL DEFAULT 1,  -- 0=false, 1=true
    side_effect INTEGER NOT NULL DEFAULT 0, -- 0=false, 1=true (显式标记)
    
    -- 来源
    source_type TEXT NOT NULL,              -- builtin / mcp / plugin
    source_server_id TEXT,                  -- MCP server id
    source_endpoint TEXT,                   -- MCP endpoint
    
    -- 状态
    enabled INTEGER NOT NULL DEFAULT 1,
    deprecated INTEGER NOT NULL DEFAULT 0,
    
    -- 时间戳
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

-- 索引
CREATE INDEX idx_skills_source ON skills(source_type);
CREATE INDEX idx_skills_enabled ON skills(enabled);
CREATE INDEX idx_skills_tags ON skills(tags);
```

---

## 3. 实施计划

> ✅ **已完成** - 2026-01-04

### Phase 1: 路由核心（预计 2-3 天）✅

#### 任务 1.1: 创建 SkillRouter 模块 ✅
- [x] 创建 `src-tauri/src/skill/router.rs`
- [x] 实现 `SkillRouter` 结构体
- [x] 实现候选检索（基于 tags + aliases + examples 关键词）

#### 任务 1.2: 实现 LLM 精排 ✅
- [x] 设计精排 Prompt
- [x] 实现 `select_and_extract` 方法
- [x] 参数校验与修复

#### 任务 1.3: 副作用门控 ✅
- [x] 给 Skill 添加 `side_effect` 字段
- [x] 实现门控逻辑：查询信号 + 副作用 = 阻止
- [x] 实现参数可抽取门槛

#### 任务 1.4: 集成到 HTTP API ✅
- [x] 新增 `/api/ai/chat/v2` 使用 SkillRouter
- [x] 保留回退逻辑（无匹配时走对话）

### Phase 2: 数据库存储（预计 1-2 天）✅

#### 任务 2.1: 创建 skills 表 ✅
- [x] 添加迁移脚本 `002_skills_table.sql`
- [x] 创建 `SkillRepository`

#### 任务 2.2: 启动加载 ✅
- [x] 数据模型 `SkillRecord` 和 `to_skill()` 转换
- [x] 支持批量 upsert（用于 MCP 同步）

#### 任务 2.3: API 支持 ✅
- [x] `/api/skills/list` - 列出所有技能
- [x] `/api/skills/:id` - 获取技能详情
- [x] `/api/skills/stats` - 获取统计信息

### Phase 3: 清理与迁移（预计 0.5 天）✅

#### 任务 3.1: 废弃旧代码 ✅
- [x] 标记 `parser.rs` 为废弃
- [x] 标记 `router.rs` 为废弃
- [x] 新版使用 SkillRouter + execute_skill_v2

#### 任务 3.2: 前端适配 ✅
- [x] 更新 `WebAIView.vue` 使用 `/api/ai/chat/v2`
- [x] 帮助信息从 SkillRegistry 动态生成
- [x] 支持 Clarify 决策的选项显示

---

## 4. 关键设计决策

### 4.1 检索策略

**第一版（简单可行）**：关键词 + tags 匹配

```rust
fn retrieve_candidates(&self, input: &str) -> Vec<SkillCandidate> {
    let input_lower = input.to_lowercase();
    let mut candidates = Vec::new();
    
    for skill in self.registry.list_enabled() {
        let score = self.calculate_match_score(&input_lower, skill);
        if score > 0.3 {
            candidates.push(SkillCandidate { skill_id: skill.id.clone(), score });
        }
    }
    
    candidates.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap());
    candidates.truncate(10); // Top-10
    candidates
}

fn calculate_match_score(&self, input: &str, skill: &Skill) -> f32 {
    let mut score = 0.0;
    
    // 别名匹配（高权重）
    for alias in &skill.aliases {
        if input.contains(&alias.to_lowercase()) {
            score += 0.8;
        }
    }
    
    // tags 匹配
    for tag in &skill.tags {
        if input.contains(&tag.to_lowercase()) {
            score += 0.3;
        }
    }
    
    // examples 匹配
    for example in &skill.examples {
        let example_lower = example.input_text.to_lowercase();
        // 简单的词重叠度
        let overlap = self.word_overlap(input, &example_lower);
        score += overlap * 0.5;
    }
    
    score
}
```

**第二版（后续优化）**：Embedding 检索
- 对 skill 的 description + examples 向量化
- 用户输入向量化后检索相似技能

### 4.2 副作用门控规则

```rust
fn apply_guardrails(&self, decision: RouteDecision) -> RouteResult {
    if let RouteDecision::Execute { skill_id, arguments, confidence } = &decision {
        let skill = self.registry.get(skill_id)?;
        
        // 规则 1: side_effect=true 且有查询信号 → 阻止
        if skill.side_effect && self.has_query_signal(&self.current_input) {
            return RouteResult::Clarify {
                message: format!(
                    "您是想查看{}还是创建新的？",
                    skill.name
                ),
                options: self.generate_clarify_options(skill_id),
            };
        }
        
        // 规则 2: 必填参数未抽取 → 阻止
        if !self.has_required_arguments(skill, arguments) {
            return RouteResult::Clarify {
                message: format!(
                    "请提供{}的内容",
                    skill.name
                ),
                options: vec![],
            };
        }
    }
    
    RouteResult::Decision(decision)
}

fn has_query_signal(&self, input: &str) -> bool {
    let query_signals = [
        "有什么", "有哪些", "有多少", "有几个",
        "查看", "列出", "显示", "看看", "找找",
        "什么", "哪些", "哪个",
    ];
    
    let input_lower = input.to_lowercase();
    query_signals.iter().any(|s| input_lower.contains(s))
}
```

### 4.3 精排 Prompt 设计

```
你是一个意图识别助手。根据用户输入和候选技能列表，选择最匹配的技能并提取参数。

## 候选技能
{{#each candidates}}
### {{name}} ({{id}})
描述: {{description_short}}
参数: {{args_schema}}
示例:
{{#each examples}}
- "{{input_text}}" → {{arguments}}
{{/each}}
---
{{/each}}

## 用户输入
"{{user_input}}"

## 输出格式（JSON）
{
  "skill_id": "选中的技能ID，如果都不匹配则为 null",
  "arguments": { ... 提取的参数 ... },
  "confidence": 0.0-1.0,
  "reasoning": "选择理由"
}
```

---

## 5. 测试计划

### 5.1 意图识别测试

| 输入 | 预期 skill_id | 预期 arguments |
|------|---------------|----------------|
| "我有什么任务" | builtin.list_tasks | {} |
| "有什么记录" | builtin.list_entries | {} |
| "创建任务：完成报告" | builtin.create_task | {"title": "完成报告"} |
| "记录：今天学了新东西" | builtin.create_entry | {"content": "今天学了新东西"} |
| "找找关于项目的内容" | builtin.search | {"query": "项目"} |
| "帮助" | builtin.help | {} |
| "你好" | null (走对话) | - |

### 5.2 副作用门控测试

| 输入 | 预期行为 |
|------|----------|
| "我有什么任务" | 走 list_tasks，不走 create_task |
| "任务" | 澄清：查看还是创建？ |
| "创建任务" | 澄清：请提供任务内容 |

---

## 6. 文件变更清单

### 新增文件
- `src-tauri/src/skill/router.rs` - 技能路由器
- `src-tauri/src/db/migrations/003_skills_table.sql` - 数据库迁移
- `src-tauri/src/db/repository/skill.rs` - Skill 仓库

### 修改文件
- `src-tauri/src/skill/types.rs` - 添加 side_effect 字段
- `src-tauri/src/skill/registry.rs` - 支持从 DB 加载
- `src-tauri/src/http_api.rs` - 修改 /api/ai/chat 路由
- `src-tauri/src/skill/mod.rs` - 导出新模块

### 废弃文件
- `src-tauri/src/intent/parser.rs` - 标记废弃
- `src-tauri/src/intent/router.rs` - 标记废弃

---

## 7. 风险与缓解

| 风险 | 影响 | 缓解措施 |
|------|------|----------|
| LLM 精排延迟 | 响应变慢 | 1. 先用关键词预筛减少候选 2. 使用快速模型 |
| 检索召回率低 | 遗漏正确技能 | 1. 丰富 examples 2. 后续加 embedding |
| 迁移影响现有功能 | 功能回退 | 1. 保留旧代码兼容 2. 逐步切换 |

---

## 8. 时间估计

| 阶段 | 任务 | 估时 |
|------|------|------|
| Phase 1 | 路由核心 | 2-3 天 |
| Phase 2 | 数据库存储 | 1-2 天 |
| Phase 3 | 清理迁移 | 0.5 天 |
| **合计** | | **3.5-5.5 天** |

---

## 9. 后续扩展

1. **Embedding 检索** - 更精准的语义匹配
2. **上下文感知** - 根据会话历史调整路由
3. **用户偏好学习** - 记录用户选择，优化候选排序
4. **技能推荐** - 根据用户行为推荐新技能


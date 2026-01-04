---
name: Skill 系统完整开发
overview: 根据 SKILL_SYSTEM_DESIGN.md 设计文档，完整实现 6 个阶段的 Skill 系统开发，包括基础架构、AI 意图识别、执行引擎、MCP 集成、安全治理和配置 UI，并建立完整的测试体系。
todos:
  - id: phase1-types
    content: "Phase 1.1: 实现 Skill/SkillCall/SkillResult 等核心类型定义"
    status: completed
  - id: phase1-registry
    content: "Phase 1.2: 实现 SkillRegistry（注册/版本管理/LLM Prompt生成）"
    status: completed
    dependencies:
      - phase1-types
  - id: phase1-validator
    content: "Phase 1.3: 实现参数校验器（JSON Schema 校验 + 修复提示）"
    status: completed
    dependencies:
      - phase1-types
  - id: phase1-trace
    content: "Phase 1.4: 实现 Trace/Audit 数据模型和脱敏策略"
    status: completed
    dependencies:
      - phase1-types
  - id: phase2-recognizer
    content: "Phase 2: 实现 AIIntentRecognizer 两阶段路由"
    status: completed
    dependencies:
      - phase1-registry
      - phase1-validator
  - id: phase3-executor
    content: "Phase 3: 实现 SkillExecutor 执行引擎"
    status: completed
    dependencies:
      - phase2-recognizer
  - id: phase4-mcp
    content: "Phase 4: 实现 MCP 集成（连接/同步/执行）"
    status: completed
    dependencies:
      - phase1-registry
  - id: phase5-security
    content: "Phase 5: 实现安全治理（Policy增强/审计日志/脱敏）"
    status: completed
    dependencies:
      - phase3-executor
      - phase1-trace
  - id: phase6-config
    content: "Phase 6: 实现配置文件解析和 Tauri 命令层"
    status: completed
    dependencies:
      - phase3-executor
  - id: phase6-ui
    content: "Phase 6: 实现前端 Skill 管理 UI"
    status: completed
    dependencies:
      - phase6-config
  - id: builtin-skills
    content: 实现 12 个内置 Skills
    status: completed
    dependencies:
      - phase1-registry
  - id: testing
    content: 完整测试（单元 + 集成 + E2E）
    status: completed
    dependencies:
      - phase6-ui
      - builtin-skills
---

# Skill 系统完整开发计划

## 架构概览

```mermaid
flowchart TB
    subgraph UserLayer [用户层]
        Input[用户输入]
        UI[前端UI]
    end

    subgraph IntentLayer [意图识别层]
        Retriever[候选检索]
        LLMSelector[LLM精选]
        ArgValidator[参数校验器]
    end

    subgraph SkillLayer [Skill层]
        Registry[SkillRegistry]
        Builtin[内置Skills]
        MCP[MCP Skills]
        Plugin[插件Skills]
    end

    subgraph ExecutionLayer [执行层]
        Executor[SkillExecutor]
        PolicyGate[Policy Gate]
        Confirm[用户确认]
    end

    subgraph AuditLayer [审计层]
        Trace[Trace Context]
        AuditLog[审计日志]
    end

    Input --> Retriever
    Retriever --> LLMSelector
    LLMSelector --> ArgValidator
    ArgValidator --> Registry
    Registry --> Builtin
    Registry --> MCP
    Registry --> Plugin
    ArgValidator --> Executor
    Executor --> PolicyGate
    PolicyGate --> Confirm
    Executor --> Trace
    Trace --> AuditLog
    Executor --> UI
```



## 核心文件结构

```javascript
src-tauri/src/
├── skill/                          # 新增 Skill 模块
│   ├── mod.rs                      # 模块入口
│   ├── types.rs                    # Skill/SkillCall/SkillResult 类型
│   ├── registry.rs                 # SkillRegistry 实现
│   ├── validator.rs                # 参数校验器
│   ├── recognizer.rs               # AI 意图识别器
│   ├── executor.rs                 # Skill 执行器
│   ├── builtin/                    # 内置 Skills
│   │   ├── mod.rs
│   │   ├── list_tasks.rs
│   │   ├── create_entry.rs
│   │   ├── search.rs
│   │   └── ...
│   ├── mcp/                        # MCP 集成
│   │   ├── mod.rs
│   │   ├── connection.rs
│   │   ├── sync.rs
│   │   └── sanitizer.rs
│   └── trace.rs                    # Trace 上下文
├── commands/
│   └── skill.rs                    # Skill 相关 Tauri 命令
└── config/
    └── skills.toml                 # Skill 配置文件
```

---

## Phase 1: 基础架构 (预计 3-4 天)

### 1.1 核心类型定义 ([`src-tauri/src/skill/types.rs`](src-tauri/src/skill/types.rs))

实现设计文档 2.1-2.3 节的数据结构：

- `Skill` - 完整 Skill 定义（含 version/schema_hash/tags 等）
- `SkillExample` - 示例定义
- `SkillCapabilities` - 能力特性（streaming/dry_run 等）
- `RiskLevel` - 风险等级枚举 (R0-R3)
- `SkillSource` - 来源（Builtin/MCP/Plugin）
- `SkillCall` - 调用请求
- `CallerContext` - 调用者上下文
- `SkillResult` - 执行结果
- `ExecutionStatus` - 执行状态
- `SideEffect` - 副作用
- `AuditEvent` - 审计事件

### 1.2 SkillRegistry ([`src-tauri/src/skill/registry.rs`](src-tauri/src/skill/registry.rs))

实现设计文档第 3 节：

- `register/unregister/get/list` - 基础 CRUD
- 按 `id@version` 管理多版本
- `schema_hash` + 缓存失效机制
- `to_llm_prompt` - 生成 LLM Prompt
- `to_brief_list/to_detailed_prompt` - 检索阶段用

### 1.3 参数校验器 ([`src-tauri/src/skill/validator.rs`](src-tauri/src/skill/validator.rs))

- 集成 `jsonschema` crate 进行 JSON Schema 校验
- `validate` - 校验参数
- `generate_repair_prompt` - 生成修复提示
- 编译后的 Schema 缓存

### 1.4 Trace/Audit 数据模型

- 扩展现有 [`src-tauri/src/db/models/audit.rs`](src-tauri/src/db/models/audit.rs)
- 添加 `TraceContext`、`TraceEvent` 结构
- 脱敏策略接口 `RedactionStrategy`

---

## Phase 2: AI 意图识别 (预计 3-4 天)

### 2.1 AIIntentRecognizer ([`src-tauri/src/skill/recognizer.rs`](src-tauri/src/skill/recognizer.rs))

实现设计文档第 4 节的两阶段路由：**阶段 1: 候选检索**

- 基于关键词/tags 匹配
- Top-K 候选选择（默认 10）

**阶段 2: LLM 精选 + 参数提取**

- 动态模型选择（根据复杂度）
- 详细 Prompt 构建
- 结构化响应解析

**阶段 3: 参数校验与修复**

- 最多 3 次修复尝试
- LLM 辅助参数修复

**阶段 4: 风险评估**

- 根据 RiskLevel 决定是否需要确认

### 2.2 替换现有 IntentParser

- 迁移 [`src-tauri/src/intent/`](src-tauri/src/intent/) 到新 Skill 系统
- 保留规则匹配作为快速路径

---

## Phase 3: 执行引擎 (预计 2-3 天)

### 3.1 SkillExecutor ([`src-tauri/src/skill/executor.rs`](src-tauri/src/skill/executor.rs))

- 执行 SkillCall 并返回 SkillResult
- 支持 `dry_run` 预演模式
- `idempotency_key` 处理
- 超时和重试机制

### 3.2 风险等级检查与确认流程

- R0/R1: 直接执行
- R2: 需要用户确认
- R3: 高风险确认 + 额外认证

### 3.3 副作用记录

- 记录 `created/updated/deleted` 资源
- 关联到 TraceContext

---

## Phase 4: MCP 集成 (预计 3-4 天)

### 4.1 MCP 连接管理 ([`src-tauri/src/skill/mcp/connection.rs`](src-tauri/src/skill/mcp/connection.rs))

- 支持 HTTP 和 stdio 传输
- 连接池管理
- 认证（Bearer Token）

### 4.2 Skills 同步 ([`src-tauri/src/skill/mcp/sync.rs`](src-tauri/src/skill/mcp/sync.rs))

- 调用 `tools/list` 获取工具列表
- 转换为 Skill 结构
- TTL + ETag 缓存机制

### 4.3 描述清理 ([`src-tauri/src/skill/mcp/sanitizer.rs`](src-tauri/src/skill/mcp/sanitizer.rs))

- 防止 Prompt Injection
- 长度限制（500 字符）

### 4.4 MCP Skill 执行

- 通过 MCP 协议调用远程工具
- 结果转换为 SkillResult

---

## Phase 5: 安全与治理 (预计 2-3 天)

### 5.1 Policy 引擎增强

- 扩展 [`src-tauri/src/policy/engine.rs`](src-tauri/src/policy/engine.rs)
- 支持白名单/黑名单
- 参数约束（allowed_values/pattern/max_length）

### 5.2 审计日志持久化

- 完善 [`src-tauri/src/db/repository/audit_repo.rs`](src-tauri/src/db/repository/audit_repo.rs)
- 批量写入优化
- 查询接口

### 5.3 脱敏策略实现

- `DefaultRedactionStrategy` 实现
- 敏感字段列表配置

---

## Phase 6: 配置与 UI (预计 2-3 天)

### 6.1 配置文件解析

- 创建 [`src-tauri/src/config/skills.toml`](src-tauri/src/config/skills.toml)
- 解析 intent_recognition/registry/mcp/security 配置

### 6.2 Tauri 命令层

- 创建 [`src-tauri/src/commands/skill.rs`](src-tauri/src/commands/skill.rs)
- `recognize_skill` - 识别意图
- `execute_skill` - 执行 Skill
- `list_skills` - 获取 Skill 列表
- `get_skill_detail` - 获取详情

### 6.3 前端 UI

- 更新 [`src/views/SettingsView.vue`](src/views/SettingsView.vue) 添加 Skill 管理
- Skill 列表展示
- 启用/禁用开关
- MCP Server 配置界面

---

## 内置 Skills 实现

根据设计文档第 10 节，实现以下 12 个内置 Skills：| ID | 风险 | 实现文件 ||---|---|---|| `builtin.list_tasks` | R0 | `builtin/list_tasks.rs` || `builtin.list_entries` | R0 | `builtin/list_entries.rs` || `builtin.search` | R0 | `builtin/search.rs` || `builtin.create_entry` | R1 | `builtin/create_entry.rs` || `builtin.create_task` | R1 | `builtin/create_task.rs` || `builtin.update_entry` | R1 | `builtin/update_entry.rs` || `builtin.complete_task` | R1 | `builtin/complete_task.rs` || `builtin.delete_entry` | R2 | `builtin/delete_entry.rs` || `builtin.get_insights` | R0 | `builtin/get_insights.rs` || `builtin.conversation` | R0 | `builtin/conversation.rs` || `builtin.help` | R0 | `builtin/help.rs` || `builtin.settings` | R1 | `builtin/settings.rs` |---

## 测试策略

### 单元测试 (每个模块)

```rust
// src-tauri/src/skill/types.rs
#[cfg(test)]
mod tests {
    #[test]
    fn test_skill_serialization() { ... }
    #[test]
    fn test_risk_level_ordering() { ... }
}
```



### 集成测试

```rust
// src-tauri/tests/skill_integration.rs
#[tokio::test]
async fn test_skill_registry_workflow() { ... }
#[tokio::test]
async fn test_intent_recognition() { ... }
```



### E2E 测试

- 前端调用 `recognize_skill` -> `execute_skill` 完整流程
- MCP 集成测试（需要 mock server）

---

## 依赖添加

```toml
# Cargo.toml 新增
jsonschema = "0.18"   # JSON Schema 校验
```

---

## 开发顺序建议

1. **Day 1-2**: Phase 1.1-1.2 (类型定义 + Registry)
2. **Day 3-4**: Phase 1.3-1.4 (校验器 + Trace)
3. **Day 5-7**: Phase 2 (AI 意图识别)
4. **Day 8-9**: Phase 3 (执行引擎)
5. **Day 10-12**: Phase 4 (MCP 集成)
6. **Day 13-14**: Phase 5 (安全治理)
7. **Day 15-16**: Phase 6 (配置 + UI)
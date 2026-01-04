# Skill Router 实现总结

> 完成日期: 2026-01-04

## 1. 项目背景

用户反馈 AI OS 的意图识别存在以下问题：
- 硬编码规则匹配，难以扩展
- "我有什么任务" 被误解为创建任务
- 帮助信息包含命令格式（如 `/task`），与自然语言交互目标不符

## 2. 解决方案

采用 **SkillRegistry + SkillRouter** 架构：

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

### 2.1 两阶段路由

**Phase 1: 候选检索**
- 基于 tags + aliases + examples 关键词匹配
- 计算匹配分数，返回 Top-N 候选

**Phase 2: LLM 精排**
- 生成结构化 Prompt
- LLM 选择最佳技能并提取参数
- 返回 `RouteDecision`: Execute / Clarify / Chat

### 2.2 副作用门控

新增 `side_effect` 字段标记有副作用的技能（创建/修改/删除）。

门控规则：
- 输入有查询信号（"有什么"、"查看"）
- 技能有副作用
- 无明确动作信号（"创建"、"删除"）
→ 返回 Clarify 决策，让用户澄清意图

## 3. 实现细节

### 3.1 核心文件

| 文件 | 说明 |
|------|------|
| `src-tauri/src/skill/router.rs` | SkillRouter 实现 |
| `src-tauri/src/skill/types.rs` | 添加 `side_effect` 字段 |
| `src-tauri/src/db/migrations/002_skills_table.sql` | skills 表迁移 |
| `src-tauri/src/db/models/skill.rs` | SkillRecord 数据模型 |
| `src-tauri/src/db/repository/skill_repo.rs` | SkillRepository |

### 3.2 API 变更

**新增 API**
```
POST /api/ai/chat/v2
Request: { input: string, useLlm?: boolean }
Response: {
  success: boolean
  message: string
  data?: any
  suggestions: string[]
  decision: RouteDecision
  processing_time_ms: number
}
```

**RouteDecision 类型**
```typescript
type RouteDecision =
  | { type: 'Execute', skill_id: string, arguments: object, confidence: number, reasoning?: string }
  | { type: 'Clarify', message: string, options: ClarifyOption[], original_input: string }
  | { type: 'Chat', message: string }
```

### 3.3 前端适配

`WebAIView.vue` 更新：
- 调用 `/api/ai/chat/v2`
- 处理 Clarify 决策，显示选项
- suggestions 从 decision.options 生成

### 3.4 帮助信息

帮助信息现从 SkillRegistry 动态生成：
- 按类别分组（查询 / 创建与修改 / 其他）
- 显示技能名称、描述、示例
- 不再包含命令格式

## 4. 测试结果

```bash
# 任务列表
POST /api/ai/chat/v2 { input: "list tasks" }
→ skill_id: builtin.list_tasks, type: Execute

# 帮助
POST /api/ai/chat/v2 { input: "help" }
→ skill_id: builtin.help, type: Execute

# 搜索
POST /api/ai/chat/v2 { input: "search meeting notes" }
→ skill_id: builtin.search, arguments: { query: "meeting notes" }
```

## 5. 后续扩展

### 5.1 已支持
- [x] 内置技能注册
- [x] skills 数据库表
- [x] MCP 技能存储（表结构已就绪）

### 5.2 待实现
- [ ] Embedding 检索（更精准的语义匹配）
- [ ] 上下文感知（根据会话历史调整路由）
- [ ] 用户偏好学习
- [ ] MCP 连接管理与技能同步

## 6. 废弃代码

以下模块已标记为废弃，暂保留向后兼容：

- `src-tauri/src/intent/parser.rs`
- `src-tauri/src/intent/router.rs`

建议在后续版本中逐步迁移并移除。

---

> 相关文档: [SKILL_ROUTER_REFACTOR.md](./SKILL_ROUTER_REFACTOR.md)


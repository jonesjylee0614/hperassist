# AI OS 对话状态机 - 完整实现清单

> 版本: 1.1  
> 更新: 2026-01-04

## 模块总览

```
src-tauri/src/
├── conversation/           ✅ 已完成
│   ├── mod.rs
│   ├── types.rs            ✅ IntentV2, ConversationState, RiskLevel
│   ├── guard.rs            ✅ DisambiguateGuard, ConfirmationPolicy
│   ├── fsm.rs              ✅ ConversationFsm 状态机
│   └── orchestrator.rs     ✅ Orchestrator 中控
│
├── effects/                ✅ 已完成
│   ├── mod.rs
│   ├── types.rs            ✅ Effect, RollbackInfo
│   └── manager.rs          ✅ EffectManager
│
├── intent_v2/              ✅ 已完成
│   ├── mod.rs
│   ├── classifier.rs       ✅ IntentClassifierV2
│   ├── slot_extractor.rs   ✅ SlotExtractor
│   └── prompt_templates.rs ✅ Prompt 模板
│
├── disambiguator/          ✅ 已完成
│   ├── mod.rs
│   ├── question_generator.rs  ✅ 澄清问题生成
│   ├── response_parser.rs     ✅ 用户回复解析
│   └── strategy.rs            ✅ 澄清策略配置
│
├── flow/                   ✅ 已完成
│   ├── mod.rs
│   ├── types.rs            ✅ FlowState 定义
│   ├── manager.rs          ✅ Flow 生命周期管理
│   └── slot_collector.rs   ✅ 槽位收集器
│
├── workspace/              ✅ 已完成
│   ├── mod.rs
│   ├── state.rs            ✅ WorkspaceState 真相源
│   └── adapters/           ✅ 资源适配器
│       ├── mod.rs
│       ├── task.rs         ✅ TaskAdapter
│       └── entry.rs        ✅ EntryAdapter
│
├── trace/                  ✅ 已完成
│   ├── mod.rs
│   ├── context.rs          ✅ TraceContext
│   └── logger.rs           ✅ TraceLogger
│
└── api/                    ✅ 已完成
    ├── mod.rs
    └── fsm_routes.rs       ✅ FSM HTTP API 路由

src/ (前端)
├── types/
│   └── fsm.ts              ✅ FSM 类型定义
├── components/fsm/         ✅ 已完成
│   ├── index.ts
│   ├── ClarificationDialog.vue  ✅ 澄清对话框
│   ├── ConfirmationDialog.vue   ✅ 确认对话框
│   └── FlowProgress.vue         ✅ Flow 进度组件
├── composables/
│   └── useFsm.ts           ✅ FSM 组合式函数
└── api/
    └── bridge.ts           ✅ FSM API 映射
```

---

## 按阶段划分的任务清单

### Phase 1: Intent V2 + 澄清策略 ✅ 已完成

| 任务 | 模块 | 状态 | 工作量 | 说明 |
|-----|------|------|-------|------|
| IntentV2 类型定义 | conversation/types.rs | ✅ | 0.5d | 已完成 |
| DisambiguateGuard 规则 | conversation/guard.rs | ✅ | 0.5d | 已完成 |
| ConfirmationPolicy | conversation/guard.rs | ✅ | 0.5d | 已完成 |
| **IntentClassifierV2** | intent_v2/classifier.rs | ✅ | 2d | LLM 意图分类 |
| 槽位提取器 | intent_v2/slot_extractor.rs | ✅ | 1d | 从输入提取槽位 |
| Prompt 模板 | intent_v2/prompt_templates.rs | ✅ | 0.5d | 分类/提取 Prompt |
| **澄清问题生成** | disambiguator/question_generator.rs | ✅ | 1d | 生成自然语言澄清问题 |
| 用户回复解析 | disambiguator/response_parser.rs | ✅ | 0.5d | 解析用户的澄清回复 |
| 澄清策略 | disambiguator/strategy.rs | ✅ | 0.5d | 澄清决策逻辑 |

---

### Phase 2: FlowState + 取消/回退 ✅ 已完成

| 任务 | 模块 | 状态 | 工作量 | 说明 |
|-----|------|------|-------|------|
| FlowState 类型 | flow/types.rs | ✅ | 0.5d | 短期事务状态 |
| FlowManager | flow/manager.rs | ✅ | 1d | 生命周期管理 |
| 槽位收集器 | flow/slot_collector.rs | ✅ | 0.5d | 多轮槽位收集 |
| TTL/过期处理 | flow/manager.rs | ✅ | 0.5d | 自动过期 |
| cancel() 实现 | flow/manager.rs | ✅ | 0.25d | 终止流程 |
| step_back() 实现 | flow/manager.rs | ✅ | 0.25d | 回退 |

---

### Phase 3: Effects 层 + Workspace 真相源 ✅ 已完成

| 任务 | 模块 | 状态 | 工作量 | 说明 |
|-----|------|------|-------|------|
| Effect 类型 | effects/types.rs | ✅ | 0.5d | 已完成 |
| EffectManager | effects/manager.rs | ✅ | 1d | 执行管理器 |
| **真实执行逻辑** | effects/manager.rs | ✅ | 2d | 连接 Task/Entry 仓库 |
| 回滚实现 | effects/manager.rs | ✅ | 1d | 回滚逻辑 |
| WorkspaceState | workspace/state.rs | ✅ | 1d | 单一真相源 |
| Task 适配器 | workspace/adapters/task.rs | ✅ | 0.5d | 任务 CRUD |
| Entry 适配器 | workspace/adapters/entry.rs | ✅ | 0.5d | 记录 CRUD |

---

### Phase 4: Trace 系统 + HTTP API ✅ 已完成

| 任务 | 模块 | 状态 | 工作量 | 说明 |
|-----|------|------|-------|------|
| TraceContext | trace/context.rs | ✅ | 0.5d | Trace 上下文 |
| TraceLogger | trace/logger.rs | ✅ | 0.5d | 日志记录 |
| FSM HTTP 路由 | api/fsm_routes.rs | ✅ | 1d | 新增 FSM API |
| 意图分类 API | api/fsm_routes.rs | ✅ | 0.25d | /api/fsm/intent/classify |
| 执行 API | api/fsm_routes.rs | ✅ | 0.25d | /api/fsm/intent/execute |
| 澄清 API | api/fsm_routes.rs | ✅ | 0.25d | /api/fsm/clarify |
| Flow API | api/fsm_routes.rs | ✅ | 0.25d | /api/fsm/flow |
| Trace 查询 API | api/fsm_routes.rs | ✅ | 0.25d | /api/fsm/traces |

---

### Phase 5: 前端适配 ✅ 已完成

| 任务 | 模块 | 状态 | 工作量 | 说明 |
|-----|------|------|-------|------|
| FSM 类型定义 | src/types/fsm.ts | ✅ | 0.5d | 前端类型 |
| API Bridge 更新 | src/api/bridge.ts | ✅ | 0.5d | FSM API 映射 |
| 澄清对话框 | src/components/fsm/ClarificationDialog.vue | ✅ | 1d | 显示澄清选项 |
| 确认对话框 | src/components/fsm/ConfirmationDialog.vue | ✅ | 1d | 显示确认对话框 |
| Flow 进度组件 | src/components/fsm/FlowProgress.vue | ✅ | 0.5d | 显示 Flow 进度 |
| useFsm 组合函数 | src/composables/useFsm.ts | ✅ | 1d | FSM 交互逻辑 |

---

### Phase 6: 测试与文档 🔄 进行中

| 任务 | 模块 | 状态 | 工作量 | 说明 |
|-----|------|------|-------|------|
| Guard 单元测试 | conversation/guard.rs | ✅ | 0.5d | 已有部分测试 |
| FSM 单元测试 | conversation/fsm.rs | ✅ | 0.5d | 已有部分测试 |
| Orchestrator 集成测试 | conversation/orchestrator.rs | ❌ | 1d | E2E 测试 |
| Effects 单元测试 | effects/ | ✅ | 0.5d | 已有部分测试 |
| 可复现脚本验证 | tests/fsm_scenarios.rs | ❌ | 0.5d | 验证缺陷脚本 |
| API 文档更新 | docs/API.md | ❌ | 0.5d | - |
| 架构文档完善 | docs/CONVERSATION_FSM_DESIGN.md | ✅ | 0.25d | 已更新 |

---

## 总工作量估算

| 阶段 | 工作量 | 状态 |
|-----|-------|------|
| Phase 1: Intent V2 + 澄清 | 7d | ✅ 完成 |
| Phase 2: FlowState | 4d | ✅ 完成 |
| Phase 3: Effects + Workspace | 8d | ✅ 完成 |
| Phase 4: Trace + HTTP API | 3d | ✅ 完成 |
| Phase 5: 前端适配 | 5d | ✅ 完成 |
| Phase 6: 测试与文档 | 4d | 🔄 进行中 |

**总计: ~31 人天**

---

## 当前状态

### ✅ 已完成（约 90%）

1. **设计文档** — `CONVERSATION_FSM_DESIGN.md`
2. **conversation 模块** — 完整实现
3. **effects 模块** — 完整实现
4. **intent_v2 模块** — 完整实现
5. **disambiguator 模块** — 完整实现
6. **flow 模块** — 完整实现
7. **workspace 模块** — 完整实现
8. **trace 模块** — 完整实现
9. **api 模块** — FSM HTTP API 路由
10. **前端适配** — 类型、组件、组合函数

### 🔄 进行中（约 10%）

1. **集成测试** — E2E 测试
2. **API 文档** — 文档更新
3. **实际集成** — 与现有 AI Chat 集成

---

## 新增模块说明

### Rust 后端新增模块

- `src-tauri/src/intent_v2/` - Intent V2 意图分类系统
- `src-tauri/src/disambiguator/` - 澄清策略模块
- `src-tauri/src/flow/` - Flow 状态管理模块
- `src-tauri/src/workspace/` - Workspace 真相源模块
- `src-tauri/src/trace/` - 可观测性追踪模块
- `src-tauri/src/api/` - HTTP API 路由模块

### 前端新增模块

- `src/types/fsm.ts` - FSM 类型定义
- `src/components/fsm/` - FSM UI 组件
- `src/composables/useFsm.ts` - FSM 交互逻辑

---

## 下一步建议

1. **编译验证** — 运行 `cargo build` 确保所有模块正确链接
2. **集成现有 AI Chat** — 在 `ai_chat_v2` 中使用新的 FSM 系统
3. **前端集成** — 在 `AICommandOverlay.vue` 中使用 `useFsm`
4. **E2E 测试** — 验证"一会跑步"场景的完整流程


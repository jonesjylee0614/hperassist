# AI OS 评估报告（HyperAssist）

> 评估基于当前仓库代码与已有文档，聚焦：完成度、风险、关键问题与改进优先级

## 1. 完成度概览（按系统）

- **Legacy /api/ai/chat**：完成度高，但已废弃（`src-tauri/src/intent/*`）
- **SkillRouter /api/ai/chat/v2**：中等完成（路由+会话完备，执行仍依赖旧 IntentRouter）
- **Planner /api/ai/chat/v3**：核心模块完成，但未接 UI、无多轮恢复
- **FSM /api/fsm**：模块齐全，但接口/执行语义与前端存在错配

> 参考：`docs/FSM_IMPLEMENTATION_CHECKLIST.md` 标注 90%，但实际集成层仍存在缺口。

## 2. 主要问题（按严重度）

### 高

1. **多条 AI 入口并行导致行为割裂**
   - `AgentView` 走 `/api/ai/chat/v2`，`WebAIView` 走 `/api/fsm/*`，`/api/ai/chat/v3` 未接 UI。
   - 结果：意图识别、数据写入、澄清确认策略不一致。
   - 证据：`src/views/AgentView.vue`, `src/views/WebAIView.vue`, `src/api/bridge.ts`, `src-tauri/src/http_api.rs`

2. **数据写入路径不一致（tasks/entries 分裂）**
   - v2/v3 写入使用 `EntryRepository`（任务以 entry_type=task 存在）
   - FSM 写入使用 `TaskAdapter`（tasks 表）
   - 结果：同类数据在不同表中，查询/写入不一致。
   - 证据：`src-tauri/src/planner/executor.rs`, `src-tauri/src/intent/router.rs`, `src-tauri/src/workspace/adapters/task.rs`

3. **FSM classify/execute 语义错配，可能导致重复执行**
   - `classify_intent` 使用 `Orchestrator.process`，可能已触发执行；前端随后 `execute_intent` 再次执行。
   - `ClassifyResult` 目前返回占位内容（domain/action 固定值）。
   - 证据：`src-tauri/src/api/fsm_routes.rs`, `src/composables/useFsm.ts`, `src-tauri/src/conversation/orchestrator.rs`

4. **v3 澄清无法续接**
   - `GuardDecision::Clarify` 只返回问题/选项，但未保存 partial_plan 或会话状态以继续。
   - 结果：用户第二句无法恢复计划执行链路。
   - 证据：`src-tauri/src/planner/mod.rs`, `src-tauri/src/planner/guard.rs`

### 中

5. **FSM 上下文未真正接入 Session**
   - `SessionContext` 转换仍有 TODO；`Orchestrator.make_context` 使用空上下文。
   - 结果：澄清与确认规则缺少上下文约束。
   - 证据：`src-tauri/src/conversation/orchestrator.rs`, `src-tauri/src/conversation/types.rs`

6. **FSM 状态查询路由疑似错配**
   - `fsm_routes` 注册路径为 `/fsm/:session_id`，前端映射为 `/api/fsm/{session_id}`。
   - 结果：状态查询可能 404。
   - 证据：`src-tauri/src/api/fsm_routes.rs`, `src/api/bridge.ts`

7. **Skill 系统未在 v2 执行路径中生效**
   - `ai_chat_v2` 路由使用 `SkillRouter`，但执行仍走旧 `IntentRouter`。
   - `SkillExecutor` 的策略与审计并未在 v2 生效。
   - 证据：`src-tauri/src/http_api.rs`, `src-tauri/src/skill/executor.rs`

8. **表单渲染链路写入未闭环**
   - `DynamicFormModal` 调用 `execute_skill`，而 `SkillExecutor` 内置技能多为模拟返回。
   - 表单提交后仅发送“已完成操作”，未消费真实返回数据。
   - 证据：`src/components/common/DynamicFormModal.vue`, `src-tauri/src/skill/executor.rs`, `src/views/AgentView.vue`

### 低

9. **Trace 关联不一致**
   - `classify_intent` 直接生成新的 `trace_id`，与 Orchestrator 内部 trace 不一致。
   - 证据：`src-tauri/src/api/fsm_routes.rs`

10. **设计文档状态落后于实现**
   - `docs/CONVERSATION_FSM_DESIGN.md` 标记“设计中”，与已落地模块不一致。

## 3. 建议优先级（精简）

1. **统一入口策略**：确定单一主链路（v2/v3/FSM），其他作为兼容层逐步收敛。
2. **统一数据模型**：任务/记录写入路径统一（tasks 表 vs entries 表）。
3. **补齐多轮闭环**：
   - FSM：classify/execute 语义分离
   - v3：保存 partial_plan + 续接机制
4. **Skill 执行落地**：v2 执行接入 `SkillExecutor`，表单与技能参数闭环。

## 4. 测试缺口

- `docs/FSM_IMPLEMENTATION_CHECKLIST.md` 标记的集成测试与可复现脚本仍缺失。
- v3 无 UI/E2E 覆盖；FSM 仅有部分单测。


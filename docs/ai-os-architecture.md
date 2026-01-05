# AI OS 架构总览（HyperAssist）

> 面向研发/产品：从用户输入一句话到意图识别、连续对话、增强交互、数据查询/写入的全链路梳理

## 1. 范围与入口

AI OS 当前同时存在多条入口链路（并行演进）：

- 旧版：`POST /api/ai/chat`（IntentParser + IntentRouter）
- SkillRouter 版：`POST /api/ai/chat/v2`（候选检索 + LLM 精排 + 副作用门控 + 会话）
- Planner 版：`POST /api/ai/chat/v3`（Plan + Read/Write 执行器，推荐但未接入 UI）
- FSM 版：`/api/fsm/*`（对话状态机 + Flow + Effects）

前端统一通过 HTTP API 调用（不使用 Tauri invoke）：`src/api/bridge.ts`。

## 2. 系统分层

- 前端（Vue 3）
  - 统一 API 调用：`src/api/bridge.ts`
  - AI Chat UI：`src/views/AgentView.vue`（v2）、`src/views/WebAIView.vue`（FSM）
- 后端（Rust + Axum）
  - HTTP API 路由入口：`src-tauri/src/http_api.rs`
  - AI OS 逻辑：SkillRouter / Planner / FSM / Session
  - 数据层：`src-tauri/src/db/*` + `workspace/*`

## 3. 用户一句话到回复（代码级链路）

### 3.1 /api/ai/chat（Legacy）

1. 前端调用：`invoke('ai_chat')` → `POST /api/ai/chat`
2. 后端：`IntentParser::parse`（`src-tauri/src/intent/parser.rs`）
3. 执行：`IntentRouter::execute`（`src-tauri/src/intent/router.rs`）
4. DB：`EntryRepository` / `Task` 相关逻辑

> 备注：该链路标记为废弃，但仍在 `http_api.rs` 中可用。

### 3.2 /api/ai/chat/v2（SkillRouter + Session）

1. UI：`AgentView` → `useLLMStore.send` → `invoke('ai_chat_v2')`
   - `src/views/AgentView.vue`
   - `src/stores/llm.ts`
2. 后端入口：`ai_chat_v2`（`src-tauri/src/http_api.rs`）
3. 会话：`SessionManager.get_or_create` + `add_user_message`
   - `src-tauri/src/session/manager.rs`
4. 上下文意图（数字选择/分页/取消/确认）：
   - `SessionManager.handle_contextual_intent`
   - `ContextualIntent` / `ListContext`（`src-tauri/src/session/types.rs`）
5. 意图识别：`SkillRouter.route`（`src-tauri/src/skill/router.rs`）
   - Phase 1：候选检索（tags/aliases/examples）
   - Phase 2：LLM 精排 + 参数提取
   - 副作用门控：查询信号 vs 写操作
6. 执行：`execute_skill_v2_with_session` → `execute_skill_v2`
   - 执行仍走旧 `IntentRouter`（v1 兼容执行）
7. 列表上下文回写：`ListContext` → `ListMeta` 返回前端
8. 响应：`suggestions` + `formAction`（可触发表单）

### 3.3 /api/ai/chat/v3（Planner）

1. 入口：`ai_chat_v3` → `AIChatHandler.handle`（`src-tauri/src/planner/mod.rs`）
2. 规划：`IntentPlanner.plan`（LLM 输出 Plan JSON）
3. 门控：`SideEffectGuard.check`（READ/WRITE/CLARIFY）
4. 执行：
   - 读：`ReadExecutor`（`src-tauri/src/planner/executor.rs`）
   - 写：`WriteExecutor`（写入 entries + audit_log）

### 3.4 /api/fsm（Conversation FSM）

1. UI：`WebAIView` → `useFsm.processInput` → `fsm_classify_intent`
2. 后端：`Orchestrator.process`（`src-tauri/src/conversation/orchestrator.rs`）
3. 意图识别：`IntentClassifierV2.classify` + SlotExtractor
   - `src-tauri/src/intent_v2/classifier.rs`
4. Guard：`DisambiguateGuard` / `ConfirmationPolicy`（`src-tauri/src/conversation/guard.rs`）
5. Flow：`FlowManager`（`src-tauri/src/flow/manager.rs`）
6. Effects：`EffectsManager` → `WorkspaceState` → `TaskAdapter/EntryAdapter`
   - `src-tauri/src/effects/manager.rs`
   - `src-tauri/src/workspace/*`

## 4. 多轮与连续性（第二次回复继续）

- **v2 会话**：
  - `session_id` 由后端生成并回传；前端 `LLMStore` 持有
  - `SessionManager` 存消息 + `ListContext`，支持“1/第一个/更多/上一页”
- **FSM 会话**：
  - `useFsm` 生成 `session_id`，`Orchestrator` 内存保存状态
  - `FlowManager` 持久化 Flow（`flows` 表）
- **v3 会话**：
  - `session_id` 只用于 trace，目前无多轮状态

## 5. 交互增强（澄清、确认、表单、分页）

- **澄清/确认（FSM）**：
  - UI 组件：`src/components/fsm/ClarificationDialog.vue` / `ConfirmationDialog.vue`
  - 后端：`DisambiguateGuard` / `ConfirmationPolicy`
- **列表选择/分页（v2）**：
  - `ListContext` + `ContextualIntent.parse`
- **动态表单（v2）**：
  - `FormAction` → `DynamicFormModal` → `execute_skill`
  - `src/components/common/DynamicFormModal.vue`

## 6. 数据查询与写入路径

- **v2/Legacy**：`IntentRouter` → `EntryRepository`（任务以 entry_type=task 存在）
- **FSM**：`EffectsManager` → `WorkspaceState` → `TaskAdapter/EntryAdapter`（tasks 表 + entries 表）
- **v3**：`ReadExecutor/WriteExecutor` → `EntryRepository`（写入 entries + audit_log）

## 7. 关键代码索引

- 前端入口：`src/views/AgentView.vue`, `src/views/WebAIView.vue`
- 统一 API 桥接：`src/api/bridge.ts`
- HTTP API：`src-tauri/src/http_api.rs`
- SkillRouter：`src-tauri/src/skill/router.rs`
- Planner：`src-tauri/src/planner/*`
- FSM：`src-tauri/src/conversation/*`, `src-tauri/src/flow/*`, `src-tauri/src/effects/*`
- 会话与上下文：`src-tauri/src/session/*`
- 数据访问：`src-tauri/src/db/*`, `src-tauri/src/workspace/*`

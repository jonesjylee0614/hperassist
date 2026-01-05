# AI OS 设计说明（HyperAssist）

> 目标：描述核心模块职责、关键数据结构、主要执行流程与交互机制，便于研发与产品统一理解与对齐

## 1. 设计目标与原则

- **统一入口 + 清晰责任链**：输入 → 意图 → 澄清/确认 → 执行 → 反馈
- **写入可控**：写操作必须可解释、可确认、可回滚
- **多轮连贯**：支持会话上下文、列表选择、分页、Flow 继续
- **可观测**：关键节点可 trace（input → intent → plan → effects）

## 2. 模块职责一览

- **API 统一入口**：`src-tauri/src/http_api.rs`
  - `/api/ai/chat`, `/api/ai/chat/v2`, `/api/ai/chat/v3`
  - `/api/fsm/*`（状态机）
- **Skill 系统**：`src-tauri/src/skill/*`
  - `SkillRegistry`：能力描述与元信息
  - `SkillRouter`：候选检索 + LLM 精排 + 副作用门控
  - `SkillExecutor`：参数校验、策略检查、执行
- **FSM 系统**：`src-tauri/src/conversation/*`
  - `Orchestrator`：状态驱动中控
  - `DisambiguateGuard` / `ConfirmationPolicy`
  - `IntentClassifierV2`：LLM + 规则 + 槽位提取
- **Flow**：`src-tauri/src/flow/*`
  - `FlowState`：槽位收集、多轮澄清、回退
- **Effects & Workspace**：`src-tauri/src/effects/*`, `src-tauri/src/workspace/*`
  - 统一写入入口，支持审计与回滚
- **Planner（V3）**：`src-tauri/src/planner/*`
  - 结构化 Plan + 读写隔离执行器
- **会话上下文**：`src-tauri/src/session/*`
  - 多轮消息、列表上下文、上下文意图解析

## 3. 关键数据结构

- **IntentV2**：`src-tauri/src/conversation/types.rs`
  - domain/action/slots/confidence/needs_disambiguation
- **Plan**（V3）：`src-tauri/src/planner/types.rs`
  - intent_kind=READ/WRITE + operation + target + args
- **Effect**：`src-tauri/src/effects/types.rs`
  - 带确认、回滚、审计字段
- **ListContext / ListMeta**：`src-tauri/src/session/types.rs`
  - 支持“第 N 个 / 更多 / 上一页”等上下文指令
- **FormAction / FormSchema**：`src-tauri/src/skill/types.rs`
  - 驱动前端动态表单渲染

## 4. 主要流程设计

### 4.1 SkillRouter（/api/ai/chat/v2）

1. 候选检索：`SkillRouter.retrieve_candidates`
2. LLM 精排：`SkillRouter.llm_select_and_extract`
3. 副作用门控：查询信号 vs 写操作 → Clarify
4. 执行：`execute_skill_v2_with_session` → 旧 `IntentRouter`
5. 会话增强：`ListContext` / `FormAction` / `suggestions`

关键文件：
- `src-tauri/src/skill/router.rs`
- `src-tauri/src/http_api.rs`（`ai_chat_v2`）

### 4.2 FSM（/api/fsm/*）

1. `Orchestrator.process`：根据 FSM 状态分发
2. `IntentClassifierV2`：规则 + LLM + 槽位提取
3. `DisambiguateGuard`：低置信度/多意图/缺槽/陈述句 → 澄清
4. `FlowManager`：保存澄清/槽位/回退
5. `EffectsManager`：统一写入，必要时确认
6. `WorkspaceState`：落地到 tasks/entries 表

关键文件：
- `src-tauri/src/conversation/orchestrator.rs`
- `src-tauri/src/intent_v2/classifier.rs`
- `src-tauri/src/flow/manager.rs`
- `src-tauri/src/effects/manager.rs`
- `src-tauri/src/workspace/state.rs`

### 4.3 Planner（/api/ai/chat/v3）

1. `IntentPlanner.plan`：LLM 输出强类型 Plan
2. `SideEffectGuard.check`：READ/WRITE/CLARIFY
3. `ReadExecutor` / `WriteExecutor`：数据库读写

关键文件：
- `src-tauri/src/planner/mod.rs`
- `src-tauri/src/planner/guard.rs`
- `src-tauri/src/planner/executor.rs`

## 5. 交互增强机制

- **澄清**：
  - FSM: `QuestionGenerator` / `ResponseParser` + `FlowManager`
  - v2: `SkillRouter` 在副作用门控/缺参时返回 Clarify
- **确认**：
  - FSM: `ConfirmationPolicy` 决定确认级别
  - v3: `SideEffectGuard` 生成确认 token
- **表单渲染**：
  - `FormAction` → `DynamicFormModal` → `execute_skill`
  - 适合显式参数收集（创建任务/搜索等）
- **列表选择/分页**：
  - `ContextualIntent.parse` + `ListContext`
  - 典型输入：`1` / `第一个` / `更多`

## 6. 会话与连续性设计

- **v2 会话**：`SessionManager` 保存 messages + list_context，支持上下文输入
- **FSM 会话**：`session_id` 绑定 Orchestrator 状态 + Flow
- **v3 会话**：目前只有 session_id/trace（未接入多轮状态）

## 7. API 约定（核心字段）

- `/api/ai/chat/v2`
  - 请求：`{ input, useLlm?, sessionId? }`
  - 响应：`{ message, suggestions, listMeta?, formAction? }`
- `/api/ai/chat/v3`
  - 响应：`{ needs_clarification, clarification?, suggestions, trace? }`
- `/api/fsm/intent/classify`
  - 响应：`needs_disambiguation` + `clarification?`
- `/api/fsm/intent/execute`
  - 响应：`requires_confirmation` + `confirmation?`

## 8. 现有 UI 绑定关系

- `AgentView` → `/api/ai/chat/v2`（含表单与建议）
- `WebAIView` → `/api/fsm/*`（澄清/确认）
- `ai_chat_v3` 仅在后端就绪，尚未接入 UI


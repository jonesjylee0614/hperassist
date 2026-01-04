---
name: HyperAssist 交互增强
overview: 解决 AI OS 窗口拖动问题，实现后端持久化的多轮对话会话管理，以及动态 Modal 表单交互功能。
todos:
  - id: fix-window-drag
    content: 修复 AI OS 窗口拖动问题 - AICommandOverlay.vue
    status: completed
  - id: session-backend
    content: 后端会话管理：Session 类型、SessionManager、数据库表
    status: completed
  - id: context-parser
    content: 上下文感知意图解析：识别选择引用、分页请求
    status: completed
    dependencies:
      - session-backend
  - id: api-enhance
    content: API 增强：session_id 参数、list_meta 响应
    status: completed
    dependencies:
      - session-backend
      - context-parser
  - id: frontend-session
    content: 前端 LLM Store 会话状态管理
    status: completed
    dependencies:
      - api-enhance
  - id: form-schema
    content: 定义 FormSchema 类型和技能返回表单逻辑
    status: completed
  - id: form-modal
    content: 实现 DynamicFormModal.vue 动态表单组件
    status: completed
    dependencies:
      - form-schema
  - id: agent-integrate
    content: AgentView 集成表单交互
    status: completed
    dependencies:
      - form-modal
---

# HyperAssist AI OS 交互增强计划

## 一、窗口拖动修复（简单）

### 问题

`AICommandOverlay.vue` 缺少 Tauri 拖动区域设置，导致 AI OS 浮窗无法拖动。

### 方案

在 [src/components/ai-command/AICommandOverlay.vue](src/components/ai-command/AICommandOverlay.vue) 添加拖动区域：

- 在容器顶部添加 `data-tauri-drag-region` 属性
- 添加 `-webkit-app-region: drag` 样式
- 输入框和按钮区域设置 `no-drag`

---

## 二、多轮对话会话管理（核心功能）

### 架构设计

```mermaid
flowchart TB
    subgraph Frontend
        A[用户输入] --> B[LLM Store]
        B --> C[API 调用携带 session_id]
    end
    
    subgraph Backend
        C --> D[SessionManager]
        D --> E{上下文感知解析}
        E -->|普通意图| F[SkillRouter]
        E -->|引用选择| G[处理列表选择]
        E -->|分页请求| H[处理分页]
        F --> I[返回结果+更新会话]
        G --> I
        H --> I
        I --> J[保存到数据库]
    end
    
    J --> K[返回响应+列表元数据]
    K --> B
```



### 后端实现

#### 1. 会话数据结构 ([src-tauri/src/session/types.rs](src-tauri/src/session/types.rs))

```rust
struct Session {
    id: String,
    user_id: Option<String>,
    // 对话历史（最近 N 条）
    messages: Vec<SessionMessage>,
    // 当前列表上下文
    list_context: Option<ListContext>,
    created_at: i64,
    updated_at: i64,
    expires_at: i64,
}

struct ListContext {
    list_type: String,  // "tasks", "entries", "search"
    items: Vec<ListItem>,
    total: i64,
    current_page: i32,
    page_size: i32,
    query: Option<String>,
}

struct ListItem {
    index: usize,      // 1-based 显示序号
    id: String,        // 实体 ID
    title: String,
    item_type: String,
}
```



#### 2. 上下文感知意图解析

扩展 [src-tauri/src/intent/parser.rs](src-tauri/src/intent/parser.rs) 或 SkillRouter：

- 识别 **选择引用**：`"3"`, `"第3个"`, `"看看第一个"`
- 识别 **分页请求**：`"更多"`, `"下一页"`, `"查看更多"`
- 识别 **确认/取消**：`"是"`, `"确定"`, `"取消"`
```rust
enum ContextualIntent {
    SelectItem(usize),       // 选择列表项
    NextPage,                // 下一页
    PrevPage,                // 上一页
    Confirm,                 // 确认
    Cancel,                  // 取消
    Normal(Intent),          // 普通意图
}
```




#### 3. 数据库表 ([src-tauri/src/db/migrations/](src-tauri/src/db/migrations/))

```sql
CREATE TABLE sessions (
    id TEXT PRIMARY KEY,
    user_id TEXT,
    messages TEXT,      -- JSON
    list_context TEXT,  -- JSON
    created_at INTEGER,
    updated_at INTEGER,
    expires_at INTEGER
);
```



#### 4. API 改进 ([src-tauri/src/http_api.rs](src-tauri/src/http_api.rs))

修改 `/api/ai/chat/v2` 请求/响应：

```rust
// 请求增加 session_id
struct AIChatV2Request {
    input: String,
    session_id: Option<String>,  // 新增
    use_llm: Option<bool>,
}

// 响应增加列表元数据
struct AIChatV2Response {
    // ... 原有字段
    session_id: String,          // 新增：会话 ID
    list_meta: Option<ListMeta>, // 新增：列表元数据
}

struct ListMeta {
    has_more: bool,
    current_page: i32,
    total_pages: i32,
    selectable: bool,  // 列表项是否可选择
}
```



### 前端实现

#### 1. LLM Store 增强 ([src/stores/llm.ts](src/stores/llm.ts))

```typescript
// 新增状态
const sessionId = ref<string | null>(null)
const listContext = ref<ListContext | null>(null)

// 发送时携带 session_id
async function send(content: string) {
    const response = await invoke('ai_chat_v2', {
        input: content,
        session_id: sessionId.value,
    })
    sessionId.value = response.session_id
    // 更新列表上下文
    if (response.list_meta) {
        listContext.value = response.list_meta
    }
}
```

---

## 三、动态表单 Modal（增强交互）

### 架构设计

```mermaid
sequenceDiagram
    participant User
    participant Frontend
    participant Backend
    
    User->>Frontend: 点击"创建新任务"
    Frontend->>Backend: POST /api/ai/chat/v2
    Backend->>Frontend: 返回 form_schema
    Frontend->>Frontend: 渲染 DynamicFormModal
    User->>Frontend: 填写并提交
    Frontend->>Backend: POST /api/skills/execute (带参数)
    Backend->>Frontend: 执行结果
```



### 后端实现

#### 1. 表单 Schema 定义 ([src-tauri/src/skill/types.rs](src-tauri/src/skill/types.rs))

```rust
struct FormSchema {
    title: String,
    fields: Vec<FormField>,
    submit_skill_id: String,
    submit_label: String,
}

struct FormField {
    name: String,
    label: String,
    field_type: FieldType,  // Text, Textarea, Date, Select, Number
    required: bool,
    placeholder: Option<String>,
    default_value: Option<String>,
    options: Option<Vec<SelectOption>>,  // for Select
}
```



#### 2. Skill 返回表单

当技能需要参数时，返回 `form_schema`：

```rust
// 在 suggestions 或专门字段中携带
struct AIChatV2Response {
    // ...
    form_action: Option<FormAction>,  // 新增
}

struct FormAction {
    trigger: String,      // "创建新任务" 对应的 suggestion
    form_schema: FormSchema,
}
```



### 前端实现

#### 1. 动态表单组件 ([src/components/common/DynamicFormModal.vue](src/components/common/DynamicFormModal.vue))

- 接收 `FormSchema` prop
- 根据 `field_type` 渲染不同控件
- 表单验证
- 提交时调用 `/api/skills/execute`

#### 2. AgentView 集成 ([src/views/AgentView.vue](src/views/AgentView.vue))

- 检测响应中的 `form_action`
- 点击 suggestion 时判断是否触发表单
- 显示 Modal 并处理提交

---

## 四、文件变更清单

| 文件 | 类型 | 变更内容 |

|------|------|----------|

| `src/components/ai-command/AICommandOverlay.vue` | 修改 | 添加拖动区域 |

| `src-tauri/src/session/mod.rs` | 新增 | 会话管理模块 |

| `src-tauri/src/session/types.rs` | 新增 | 会话数据结构 |

| `src-tauri/src/session/manager.rs` | 新增 | SessionManager |

| `src-tauri/src/db/migrations/*.sql` | 新增 | sessions 表 |

| `src-tauri/src/intent/parser.rs` | 修改 | 上下文感知解析 |

| `src-tauri/src/http_api.rs` | 修改 | API 增强 |

| `src/stores/llm.ts` | 修改 | 会话状态管理 |

| `src/components/common/DynamicFormModal.vue` | 新增 | 动态表单组件 |

| `src/views/AgentView.vue` | 修改 | 集成表单交互 |

| `src/types/skill.ts` | 修改 | 新增 FormSchema 类型 |---

## 五、实施建议

1. **分阶段实施**：先完成窗口拖动（5分钟），再实现多轮对话核心功能，最后添加动态表单
2. **多轮对话优先**：这是用户最关注的痛点
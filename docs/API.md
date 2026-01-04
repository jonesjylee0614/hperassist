# HyperAssist API 文档

## Tauri 命令

所有 Tauri 命令通过 `@tauri-apps/api/core` 的 `invoke` 函数调用。

### Entry 命令

#### `get_entries`

获取 Entry 列表。

```typescript
import { invoke } from '@tauri-apps/api/core'

const response = await invoke('get_entries', {
  query: {
    page: 1,
    pageSize: 20,
    entryType: 'idea',
    securityLevel: 1,
  }
})
```

**参数**:
- `query.page` (number, 可选): 页码，默认 1
- `query.pageSize` (number, 可选): 每页数量，默认 20
- `query.entryType` (string, 可选): 类型过滤
- `query.securityLevel` (number, 可选): 安全等级过滤

**返回**:
```typescript
{
  entries: Entry[]
  total: number
  page: number
  pageSize: number
  hasMore: boolean
}
```

#### `get_entry`

获取单个 Entry。

```typescript
const entry = await invoke('get_entry', { id: 'xxx' })
```

#### `create_entry`

创建 Entry。

```typescript
const entry = await invoke('create_entry', {
  request: {
    content: '这是一个想法',
    securityLevel: 1,
    entryType: 'idea',
  }
})
```

#### `update_entry`

更新 Entry。

```typescript
const entry = await invoke('update_entry', {
  request: {
    id: 'xxx',
    content: '更新后的内容',
  }
})
```

#### `delete_entry`

删除 Entry（软删除）。

```typescript
await invoke('delete_entry', { id: 'xxx' })
```

### Task 命令

#### `get_tasks`

获取任务列表。

```typescript
const tasks = await invoke('get_tasks', {
  query: {
    status: 'pending',
    priority: 2,
  }
})
```

#### `create_task`

创建任务。

```typescript
const task = await invoke('create_task', {
  request: {
    title: '完成报告',
    priority: 2,
    dueDate: Date.now() + 86400000,
    securityLevel: 1,
  }
})
```

#### `get_today_schedule`

获取今日调度。

```typescript
const schedule = await invoke('get_today_schedule')
// 返回: { items, completedToday, totalToday, insights }
```

### Search 命令

#### `search`

搜索内容。

```typescript
const results = await invoke('search', {
  request: {
    query: '关键词',
    type: 'hybrid', // 'fts' | 'semantic' | 'hybrid'
    page: 1,
    pageSize: 50,
  }
})
```

### LLM 命令

#### `chat_with_llm`

与 LLM 对话。

```typescript
const response = await invoke('chat_with_llm', {
  request: {
    prompt: '帮我总结今天的记录',
    context: ['相关上下文'],
    maxTokens: 2048,
    temperature: 0.7,
    provider: 'local', // 'local' | 'cloud'
  }
})
```

#### `check_llm_availability`

检查 LLM 可用性。

```typescript
const status = await invoke('check_llm_availability')
// 返回: { localAvailable, cloudAvailable, localModels }
```

### Security 命令

#### `unlock_database`

解锁数据库。

```typescript
await invoke('unlock_database', { password: 'xxx' })
```

#### `lock_database`

锁定数据库。

```typescript
await invoke('lock_database')
```

#### `check_policy`

检查策略。

```typescript
const decision = await invoke('check_policy', {
  request: {
    action: 'send_to_llm',
    securityLevel: 2,
    targetId: 'xxx',
  }
})
```

#### `get_audit_logs`

获取审计日志。

```typescript
const logs = await invoke('get_audit_logs', { limit: 100 })
```

### System 命令

#### `get_settings`

获取设置。

```typescript
const settings = await invoke('get_settings')
```

#### `save_settings`

保存设置。

```typescript
await invoke('save_settings', { settings: {...} })
```

#### `get_insights`

获取洞察数据。

```typescript
const insights = await invoke('get_insights')
```

## 类型定义

### Entry

```typescript
interface Entry {
  id: string
  content: string
  securityLevel: 0 | 1 | 2 | 3
  entryType: 'idea' | 'task' | 'diary' | 'knowledge' | 'emotion' | 'unknown'
  status: 'active' | 'archived' | 'deleted'
  createdAt: number
  updatedAt: number
  deletedAt?: number
  version: number
}
```

### Task

```typescript
interface Task {
  id: string
  entryId?: string
  title: string
  description?: string
  status: 'pending' | 'in_progress' | 'completed' | 'cancelled'
  priority: 0 | 1 | 2 | 3
  dueDate?: number
  completedAt?: number
  securityLevel: number
  tags: string[]
  createdAt: number
  updatedAt: number
}
```

### SearchResult

```typescript
interface SearchResult {
  id: string
  type: 'entry' | 'task'
  title: string
  snippet: string
  score: number
  highlights: string[]
  createdAt: number
}
```

### AuditLogEntry

```typescript
interface AuditLogEntry {
  id: string
  action: string
  targetId?: string
  targetType?: string
  securityLevel: number
  decision: 'allow' | 'deny' | 'confirm' | 'grant'
  reasonCode?: string
  contextHash?: string
  createdAt: number
}
```

## 错误处理

所有命令在出错时会抛出字符串错误：

```typescript
try {
  await invoke('xxx')
} catch (error) {
  console.error('Error:', error) // error 是字符串
}
```

常见错误码：
- `数据库错误`: SQLite 操作失败
- `未找到`: 请求的资源不存在
- `策略拒绝`: 操作被安全策略拒绝
- `数据库未解锁`: 需要先解锁数据库


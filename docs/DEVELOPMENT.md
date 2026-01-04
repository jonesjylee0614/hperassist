# HyperAssist 开发指南

## 架构概述

HyperAssist 采用 **HTTP API 统一架构**：

```
┌──────────────────────────────────────────────────────────────┐
│                     前端 (Vue 3)                              │
│                                                              │
│   Tauri WebView / 浏览器                                      │
│        │                                                     │
│        └─────────────────────┬───────────────────────────────┤
│                              │ HTTP                          │
│                              ▼                               │
│   ┌──────────────────────────────────────────────────────┐   │
│   │                  后端 (Rust)                          │   │
│   │                                                      │   │
│   │   http_api.rs (Axum)    ← 统一入口                   │   │
│   │        │                                             │   │
│   │        ├── commands/     业务逻辑                    │   │
│   │        ├── job/          异步任务系统                │   │
│   │        ├── llm/          LLM 调用                    │   │
│   │        └── db/           数据库操作                  │   │
│   └──────────────────────────────────────────────────────┘   │
└──────────────────────────────────────────────────────────────┘
```

**重要**：不使用 Tauri invoke (IPC)，所有数据通信都通过 HTTP API。

## 环境要求

- **Node.js**: >= 18.0
- **Rust**: >= 1.75
- **环境变量**: `BAILIAN_API_KEY` (阿里百炼 API Key)

## 快速开始

### 1. 安装依赖

```bash
npm install
```

### 2. 启动开发服务器

```bash
# Windows
.\scripts\dev.bat start
```

或者分开启动（推荐前端开发时使用）：

```bash
# 先启动后端
.\scripts\dev.bat backend

# 然后在另一个终端启动前端
.\scripts\dev.bat frontend
```

### 3. 访问应用

- **Tauri 桌面应用**: 自动打开
- **浏览器**: http://localhost:1420
- **HTTP API**: http://127.0.0.1:3721

## 项目结构

```
HyperAssist/
├── src/                      # Vue 3 前端
│   ├── api/
│   │   └── bridge.ts         # HTTP API 调用封装
│   ├── components/           # 组件
│   │   ├── common/           # 通用组件
│   │   └── launcher/         # Launcher 组件
│   ├── views/                # 页面视图
│   ├── stores/               # Pinia 状态管理
│   ├── composables/          # 组合式函数
│   └── types/                # TypeScript 类型
│
├── src-tauri/                # Rust 后端
│   └── src/
│       ├── http_api.rs       # HTTP API 路由 (统一入口)
│       ├── commands/         # 业务命令模块
│       ├── db/               # 数据库层
│       ├── job/              # 异步 Job 系统
│       ├── llm/              # LLM Gateway
│       ├── crypto/           # 加密模块
│       ├── security/         # 安全分级
│       └── policy/           # 策略引擎
│
├── scripts/                  # 开发脚本
│   └── dev.bat               # Windows 开发启动脚本
│
└── docs/                     # 文档
```

## 添加新 API

### 1. 后端：添加 HTTP 路由

在 `src-tauri/src/http_api.rs` 中：

```rust
// 1. 添加路由
Router::new()
    .route("/api/your-endpoint", post(your_handler))

// 2. 实现处理函数
async fn your_handler(
    State(state): State<Arc<ApiState>>,
    Json(request): Json<YourRequest>,
) -> Result<Json<YourResponse>, (StatusCode, String)> {
    // 实现逻辑
}
```

### 2. 前端：添加 API 映射

在 `src/api/bridge.ts` 的 `apiMapping` 中添加：

```typescript
const apiMapping = {
  // ...
  'your_command': { method: 'POST', path: '/api/your-endpoint', bodyKey: 'request' },
}
```

### 3. 前端：调用 API

```typescript
import { invoke } from '@/api/bridge'

const result = await invoke<YourResponse>('your_command', {
  request: { /* ... */ }
})
```

## 命名规范

| 位置 | 规范 | 示例 |
|------|------|------|
| Job 系统 | snake_case | `job_id`, `current_step` |
| LLM API | camelCase | `tokensUsed`, `maxTokens` |
| 其他 API | camelCase | `createdAt`, `pageSize` |

**原因**: Rust 后端对部分结构体使用了 `#[serde(rename = "camelCase")]`。

## 开发规范

### 前端

- Vue 3 Composition API
- TypeScript 严格模式
- Tailwind CSS 原子化样式
- Pinia 状态管理

### 后端

- Rust 2021 Edition
- 异步编程使用 Tokio
- HTTP 服务使用 Axum
- 错误处理使用 thiserror
- 日志使用 tracing

## 调试技巧

### 前端调试

1. 使用 Vue DevTools 浏览器扩展
2. 在浏览器中按 `F12` 打开开发者工具
3. 查看 Console 中的 `[Bridge]`、`[LLMStore]` 等日志

### 后端调试

1. 查看终端中的日志输出
2. 使用 Postman 直接测试 API: `http://127.0.0.1:3721/api/health`

### 数据库位置

```
Windows: %APPDATA%/com.hyperassist.app/hyper_assist.db
```

## LLM 配置

### 阿里百炼 (推荐)

设置环境变量：

```bash
set BAILIAN_API_KEY=your-api-key
```

### 本地模型 (Ollama)

1. 安装 Ollama: https://ollama.ai
2. 拉取模型: `ollama pull qwen2.5:7b`
3. 启动服务: `ollama serve`

## 常见问题

### Q: HTTP API 不可用

A: 确保后端已启动。运行 `.\scripts\dev.bat backend` 启动后端。

### Q: LLM 调用失败

A: 检查 `BAILIAN_API_KEY` 环境变量是否设置。

### Q: 前端修改不生效

A: HTTP API 架构下，前端修改会即时热更新。如果不生效，尝试刷新页面。

### Q: 后端修改不生效

A: 需要重新启动后端。按 `Ctrl+C` 停止，然后重新运行 `.\scripts\dev.bat start`。

## 许可证

MIT License

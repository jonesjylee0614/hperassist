# HyperAssist 架构文档

> 更新日期: 2026-01-04

## 架构概述

HyperAssist 采用 **HTTP API 统一架构**，无论是 Tauri 桌面应用还是浏览器，都通过 HTTP API 与后端通信。

```
┌──────────────────────────────────────────────────────────────────┐
│                         HyperAssist                               │
├──────────────────────────────────────────────────────────────────┤
│                                                                  │
│   ┌────────────────────────────────────────────────────────┐     │
│   │                    前端 (Vue 3)                         │     │
│   │                                                        │     │
│   │   运行环境: Tauri WebView / 浏览器                      │     │
│   │                                                        │     │
│   │   ┌─────────────────────────────────────────────────┐  │     │
│   │   │  bridge.ts - API 桥接层                          │  │     │
│   │   │                                                 │  │     │
│   │   │  • invoke() - HTTP API 调用                     │  │     │
│   │   │  • getWindow() - 窗口控制 (Tauri only)          │  │     │
│   │   │  • listen()/emit() - 事件监听                   │  │     │
│   │   └─────────────────────────────────────────────────┘  │     │
│   └─────────────────────────┬──────────────────────────────┘     │
│                             │                                    │
│                             │ HTTP (localhost:3721)              │
│                             ▼                                    │
│   ┌────────────────────────────────────────────────────────┐     │
│   │                    后端 (Rust)                          │     │
│   │                                                        │     │
│   │   ┌─────────────────────────────────────────────────┐  │     │
│   │   │  http_api.rs - HTTP API 路由 (Axum)              │  │     │
│   │   │                                                 │  │     │
│   │   │  统一入口，处理所有前端请求                       │  │     │
│   │   └─────────────────────────────────────────────────┘  │     │
│   │                         │                              │     │
│   │                         ▼                              │     │
│   │   ┌─────────────────────────────────────────────────┐  │     │
│   │   │              业务逻辑层                           │  │     │
│   │   │                                                 │  │     │
│   │   │  commands/   - 业务命令                          │  │     │
│   │   │  job/        - 异步任务系统                      │  │     │
│   │   │  llm/        - LLM Gateway                      │  │     │
│   │   │  db/         - 数据库操作                        │  │     │
│   │   │  crypto/     - 加密模块                          │  │     │
│   │   │  security/   - 安全分级                          │  │     │
│   │   └─────────────────────────────────────────────────┘  │     │
│   └────────────────────────────────────────────────────────┘     │
│                                                                  │
└──────────────────────────────────────────────────────────────────┘
```

## 为什么选择 HTTP API 统一架构？

### 优点

1. **代码统一**
   - 前端只需维护一套 API 调用逻辑
   - Tauri 应用和浏览器使用完全相同的代码路径
   - 减少了双模式带来的复杂性

2. **调试方便**
   - 可以使用浏览器 DevTools 查看网络请求
   - 可以使用 Postman、curl 等工具直接测试 API
   - 问题更容易定位和排查

3. **热更新即时生效**
   - 前端代码修改后，无需重启后端
   - 开发效率更高

4. **符合现代趋势**
   - Notion、Slack、Figma 等应用都采用类似架构
   - 便于未来扩展（如移动端、Web 版）

### 与 Tauri invoke 的对比

| 特性 | HTTP API | Tauri invoke |
|------|----------|--------------|
| 性能 | 略低（本地回环，约 1ms） | 更高（IPC） |
| 代码复杂度 | 低（统一路径） | 高（双路径） |
| 调试便利性 | 高 | 中 |
| 热更新 | 前端即时生效 | 前端即时生效 |
| 安全性 | 仅本地访问 | 进程隔离 |

**结论**：对于 LLM 调用等本身就耗时的操作，HTTP 的额外开销可以忽略不计。

## 端口分配

| 服务 | 端口 | 说明 |
|------|------|------|
| Vite 开发服务器 | 1420 | 前端热更新 |
| HTTP API | 3721 | 后端服务 |

## 关键文件说明

### 前端

```
src/
├── api/
│   └── bridge.ts          # API 桥接层，统一的 invoke 函数
├── stores/
│   ├── llm.ts             # LLM 对话状态管理
│   └── job.ts             # Job 系统状态管理
└── types/
    ├── api.ts             # API 类型定义
    └── job.ts             # Job 系统类型定义
```

### 后端

```
src-tauri/src/
├── http_api.rs            # HTTP API 路由 (统一入口)
├── commands/              # 业务命令模块
│   ├── entry.rs           # Entry CRUD
│   ├── task.rs            # Task CRUD
│   ├── llm.rs             # LLM 调用
│   ├── job.rs             # Job 系统
│   └── ...
├── job/                   # Job 异步系统
│   ├── manager.rs         # Job 管理器
│   ├── executor.rs        # Job 执行器
│   └── types.rs           # Job 类型定义
└── llm/                   # LLM Gateway
    └── cloud/
        └── bailian.rs     # 阿里百炼客户端
```

## 命名规范

由于历史原因，不同模块使用不同的命名规范：

| 模块 | 规范 | 示例 |
|------|------|------|
| Job 系统 | snake_case | `job_id`, `current_step`, `created_at` |
| LLM API | camelCase | `tokensUsed`, `maxTokens`, `finishReason` |
| 其他 API | camelCase | `createdAt`, `pageSize`, `entryType` |

**原因**：Rust 后端对 LLM 相关结构体使用了 `#[serde(rename = "camelCase")]`。

## 数据流

### LLM 对话流程

```
1. 用户在 AgentView 输入消息
           │
           ▼
2. llm.ts store 调用 invoke('submit_job', ...)
           │
           ▼
3. bridge.ts 发送 HTTP POST /api/jobs
           │
           ▼
4. http_api.rs 接收请求，调用 job_manager.submit()
           │
           ▼
5. JobManager 将任务加入队列，返回 job_id
           │
           ▼
6. 前端开始轮询 GET /api/jobs/{job_id}
           │
           ▼
7. JobExecutor 执行 LLM 调用 (bailian.rs)
           │
           ▼
8. Job 状态变为 done，前端获取结果
           │
           ▼
9. 显示 AI 回复
```

## 开发指南

### 添加新 API

1. **后端**: 在 `http_api.rs` 添加路由和处理函数
2. **前端**: 在 `bridge.ts` 的 `apiMapping` 添加映射
3. **类型**: 在 `src/types/` 定义相关类型

详见 [DEVELOPMENT.md](./DEVELOPMENT.md)

## 相关文档

- [README.md](../README.md) - 项目概述
- [DEVELOPMENT.md](./DEVELOPMENT.md) - 开发指南
- [DEBUGGING.md](./DEBUGGING.md) - 调试指南


# HyperAssist - 超级个人助手

> 以你为中心的个人认知与执行中枢

## 产品定位

HyperAssist 是你长期思考、记忆、决策、执行的"第二大脑 + 行动系统"。

### 核心能力

- **低摩擦记录**：操作系统级全局唤醒，一行输入
- **理解长期模式**：AI 负责结构化、总结与关联
- **做更清醒的决策**：基于历史行为与能量模型的动态调度
- **可控自动化**：安全分级 + 策略门 + 审计

## 技术架构

```
┌─────────────────────────────────────────────────────────────┐
│                    HyperAssist 架构                          │
├─────────────────────────────────────────────────────────────┤
│                                                             │
│   ┌─────────────────────────────────────────────────────┐   │
│   │          Vue 3 前端 (Tauri WebView / 浏览器)         │   │
│   │                                                     │   │
│   │   • 组件层：Vue 3 + TypeScript + Tailwind CSS       │   │
│   │   • 状态管理：Pinia                                  │   │
│   │   • 数据通信：HTTP API (统一架构)                    │   │
│   │   • 窗口控制：Tauri API (仅 Tauri 环境)             │   │
│   └────────────────────────┬────────────────────────────┘   │
│                            │ HTTP (localhost:3721)          │
│                            ▼                                │
│   ┌─────────────────────────────────────────────────────┐   │
│   │                    Rust 后端                         │   │
│   │                                                     │   │
│   │   • HTTP API (Axum)     • Job 异步系统              │   │
│   │   • SQLCipher 加密存储  • LLM Gateway               │   │
│   │   • 安全策略引擎        • Agent Runtime             │   │
│   └─────────────────────────────────────────────────────┘   │
│                                                             │
└─────────────────────────────────────────────────────────────┘
```

### 技术栈

| 层级 | 技术 |
|------|------|
| **桌面框架** | Tauri 2.0 |
| **前端** | Vue 3 + TypeScript + Tailwind CSS + Pinia |
| **后端** | Rust + Axum HTTP Server |
| **数据库** | SQLCipher (加密 SQLite) |
| **LLM** | 阿里百炼 / 本地 Ollama |

### 为什么选择 HTTP API 统一架构？

1. **代码统一**：Tauri 应用和浏览器使用完全相同的代码路径
2. **调试方便**：可以使用浏览器 DevTools、Postman 等工具
3. **热更新即时生效**：前端代码修改无需重启
4. **符合现代趋势**：Notion、Slack 等应用都采用类似架构

## 安全设计

### 四级安全模型

| 等级 | 名称 | 说明 |
|------|------|------|
| L0 | Public | 可同步，可送 LLM |
| L1 | Personal | 可同步，可送 LLM（裁剪） |
| L2 | Secret | 可同步（密文），默认不送 LLM |
| L3 | Air-gapped | 永不离开本机 |

## 快速开始

### 环境要求

- Node.js >= 18
- Rust >= 1.75
- 环境变量：`BAILIAN_API_KEY` (阿里百炼 API Key)

### 安装依赖

```bash
npm install
```

### 开发模式

```bash
# Windows
.\scripts\dev.bat start

# 或分开运行
.\scripts\dev.bat backend   # 只启动后端
.\scripts\dev.bat frontend  # 只启动前端 (需要先启动后端)
```

开发服务器：
- **前端**: http://localhost:1420
- **HTTP API**: http://127.0.0.1:3721

### 构建发布

```bash
npm run tauri:build
```

## 项目结构

```
HyperAssist/
├── src/                    # Vue 3 前端
│   ├── api/                # API 桥接层 (HTTP API 调用)
│   ├── components/         # 通用组件
│   ├── views/              # 页面视图
│   ├── stores/             # Pinia 状态管理
│   ├── composables/        # 组合式函数
│   └── types/              # TypeScript 类型
│
├── src-tauri/              # Rust 后端
│   └── src/
│       ├── http_api.rs     # HTTP API 路由 (统一入口)
│       ├── commands/       # 业务命令
│       ├── db/             # 数据库层
│       ├── job/            # Job 异步系统
│       ├── llm/            # LLM Gateway
│       ├── crypto/         # 加密模块
│       ├── security/       # 安全分级
│       └── policy/         # 策略引擎
│
├── scripts/                # 开发脚本
│   └── dev.bat             # 开发环境启动脚本
│
└── docs/                   # 文档
```

## 开发指南

### 添加新 API

1. 在 `src-tauri/src/http_api.rs` 中添加路由和处理函数
2. 在 `src/api/bridge.ts` 的 `apiMapping` 中添加映射
3. 在 `src/types/` 中定义相关类型

### 命名规范

| 位置 | 规范 | 示例 |
|------|------|------|
| Job 系统 | snake_case | `job_id`, `current_step` |
| LLM API | camelCase | `tokensUsed`, `maxTokens` |
| 其他 API | camelCase | `createdAt`, `pageSize` |

## 许可证

MIT License

---

> 它比任何工具都更懂你过去在想什么、为什么这么做，以及接下来你最该做什么。

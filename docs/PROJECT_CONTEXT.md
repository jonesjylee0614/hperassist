# HyperAssist 项目核心概况文档

> 本文档用于快速了解项目结构，避免每次重复读取代码。每次功能变更后应同步更新此文档。

**最后更新**: 2026-01-04

---

## 一、项目概述

HyperAssist 是一个基于 **Tauri 2.0 + Vue 3 + Rust** 构建的超级个人助手，实现本地优先、端到端加密的个人认知与执行中枢。

### 技术栈
- **前端**: Vue 3 + TypeScript + Vite + Tailwind CSS + Pinia
- **后端**: Rust + Tauri 2.0 + SQLCipher
- **AI**: 阿里云百炼 (DashScope) API + 本地 Ollama

---

## 二、目录结构概要

```
HyperAssist/
├── src/                    # Vue 前端
│   ├── views/              # 页面组件
│   ├── components/         # 通用组件
│   ├── stores/             # Pinia 状态管理
│   ├── composables/        # 组合式函数
│   ├── types/              # TypeScript 类型
│   └── api/bridge.ts       # Tauri 命令桥接
│
├── src-tauri/src/          # Rust 后端
│   ├── commands/           # Tauri 命令层
│   ├── db/                 # 数据库层
│   ├── llm/                # LLM Gateway
│   ├── agent/              # Agent Runtime
│   ├── intent/             # 意图识别
│   ├── ai/                 # AI 处理
│   └── ...
│
└── docs/                   # 文档
```

---

## 三、核心路由与页面

| 路由 | 视图组件 | 说明 |
|------|----------|------|
| `/inbox` | InboxView.vue | 收件箱，记录流 |
| `/today` | TodayView.vue | 今日视图 |
| `/search` | SearchView.vue | 搜索 |
| `/timeline` | TimelineView.vue | 时间轴 |
| `/insight` | InsightView.vue | 洞察 |
| `/agent` | AgentView.vue | Agent 对话 |
| `/settings` | SettingsView.vue | 设置 |
| `/ai-command` | AICommandView.vue | AI 命令窗口 (独立窗口) |
| `/web` | WebAIView.vue | Web 模式 AI 界面 |

---

## 四、Agent/Tools 列表

### 4.1 工具注册表 (registry.rs)

| 工具名 | 描述 | 风险等级 |
|--------|------|----------|
| `search` | 搜索用户记录 | R0 (只读) |
| `read_file` | 读取文件内容 | R0 (只读) |
| `create_entry` | 创建新记录 | R1 (可写) |

### 4.2 Planner 默认工具 (planner.rs)

| 工具名 | 描述 | 参数 |
|--------|------|------|
| `create_entry` | 创建新记录条目 | content, entry_type |
| `search_entries` | 搜索记录条目 | query, entry_type |
| `update_entry` | 更新记录条目 | id, content, status |
| `send_notification` | 发送通知提醒 | title, body |
| `schedule_reminder` | 设置定时提醒 | message, time |
| `generate_summary` | 生成内容摘要 | entry_ids, summary_type |

---

## 五、意图类型 (Intent)

定义在 `src-tauri/src/intent/types.rs`:

| 意图 | 描述 | 示例 |
|------|------|------|
| CreateEntry | 创建记录 | "记录：今天学了 Rust" |
| Search | 搜索 | "?会议记录", "搜索 xxx" |
| ManageTask | 任务管理 | "/task 完成文档" |
| GetInsight | 获取洞察 | "总结本周" |
| SystemCommand | 系统命令 | "/settings", "/sync" |
| Conversation | 对话 | 无法识别时的默认 |
| Help | 帮助 | "帮助", "?" |

---

## 六、LLM 配置

### 6.1 当前配置 (config.rs)

```rust
pub struct AppConfig {
    pub llm_provider: String,       // "bailian" | "local"
    pub prefer_local_llm: bool,     
    
    // 百炼配置
    pub bailian_endpoint: String,   // "https://dashscope.aliyuncs.com/compatible-mode/v1"
    pub bailian_model: String,      // 默认 "qwen-max"
    
    // Ollama 配置
    pub ollama_endpoint: String,    // "http://localhost:11434"
    pub local_model: String,        // "qwen2.5:7b"
}
```

### 6.2 百炼模型 (bailian.rs)

| 模型 | 说明 | 用途 |
|------|------|------|
| qwen-turbo | 快速响应，成本最低 | 意图识别、简单任务 |
| qwen-plus | 平衡性能和成本 | 日常对话、中等任务 |
| qwen-max | 最强大 | 复杂推理 |
| qwen3-max | 最新版最强 | 复杂 Agent 任务 |
| qwen-long | 超长上下文 | 长文处理 |

### 6.3 多模型路由配置 (已实现)

| 级别 | 默认模型 | 用途 |
|------|----------|------|
| 初级 (basic) | qwen-turbo | 意图识别、简单任务 |
| 中级 (standard) | qwen-plus | 普通对话、搜索总结 |
| 高级 (advanced) | qwen3-max | 复杂 Agent、深度推理 |

配置文件: `src-tauri/src/config.rs` 中的 `ModelTierConfig`
路由逻辑: `src-tauri/src/llm/router.rs`

#### API 端点
- `GET /api/agent/model-tiers` - 获取模型级别信息
- `GET /api/agent/model-config` - 获取当前配置
- `POST /api/agent/model-config` - 更新配置
- `POST /api/agent/assess-complexity` - 评估任务复杂度
- `POST /api/agent/recommend-model` - 获取推荐模型

---

## 七、关键组件

### 7.1 前端组件

- `AppSidebar.vue` - 侧边栏导航
- `AppTitlebar.vue` - 标题栏
- `AICommandOverlay.vue` - AI 命令浮窗
- `LauncherOverlay.vue` - 快速输入浮窗
- `SecurityLevelSelector.vue` - 安全等级选择器

### 7.2 Pinia Stores

| Store | 文件 | 用途 |
|-------|------|------|
| useEntryStore | entry.ts | 记录状态管理 |
| useTaskStore | task.ts | 任务状态 |
| useSearchStore | search.ts | 搜索状态 |
| useLLMStore | llm.ts | LLM 对话状态 |
| useSettingsStore | settings.ts | 设置状态 |
| useSecurityStore | security.ts | 安全等级状态 |

---

## 八、Tauri 命令 (Commands)

定义在 `src-tauri/src/commands/`:

### entry.rs
- `create_entry` - 创建记录
- `get_entry` - 获取单条记录
- `list_entries` - 列表查询
- `update_entry` - 更新记录
- `delete_entry` - 删除记录

### llm.rs
- `chat_with_llm` - LLM 对话
- `check_llm_availability` - 检查 LLM 可用性

### intent.rs
- `parse_intent` - 解析用户意图
- `execute_intent` - 执行意图

### search.rs
- `search_entries` - 全文搜索

### system.rs
- `hide_ai_command` - 隐藏 AI 命令窗口
- `show_main_window` - 显示主窗口

---

## 九、数据库表结构

主要表 (SQLCipher):

| 表名 | 说明 |
|------|------|
| entries | 记录条目（加密） |
| derived | AI 派生数据 |
| tasks | 任务状态 |
| links | 关联关系 |
| audit_log | 审计日志 |
| oplog | 同步日志 |

---

## 十、安全等级

| 等级 | 名称 | 说明 |
|------|------|------|
| L0 | Public | 公开，可发送云端 |
| L1 | Personal | 个人，可发送云端（裁剪） |
| L2 | Secret | 机密，仅本地 LLM |
| L3 | Airgapped | 气隙，完全离线 |

---

## 十一、热键配置

| 功能 | 默认热键 |
|------|----------|
| AI 命令窗口 | Win + Space |
| 快速记录 | Ctrl + Shift + L |
| 快速搜索 | Ctrl + K |

---

## 十二、已完成功能 (2026-01-04)

- [x] 多模型路由（初/中/高级）
- [x] Agent 列表展示页面（设置中）
- [x] AI OS 独立入口（侧边栏）
- [x] qwen3-max 支持
- [x] 任务复杂度自动判断

## 十三、待开发功能

- [ ] 模型配置持久化到数据库
- [ ] 更多 Agent 工具扩展

---

## 十四、环境变量

| 变量名 | 说明 |
|--------|------|
| BAILIAN_API_KEY | 百炼 API 密钥 |

---

*本文档应在每次功能变更后同步更新*


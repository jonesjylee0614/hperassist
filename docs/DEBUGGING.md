# HyperAssist 调试指南

本文档提供项目的开发调试指南，包括环境配置、服务启动、常见问题排查等。

## 一、开发环境要求

### 1.1 必备软件

| 软件 | 版本要求 | 说明 |
|------|---------|------|
| Node.js | >= 18.x | 前端构建 |
| npm | >= 9.x | 包管理 |
| Rust | >= 1.75 | 后端编译 |
| Visual Studio Build Tools | 2019/2022 | Windows C++ 编译环境 |

### 1.2 可选软件

| 软件 | 用途 |
|------|------|
| Ollama | 本地 LLM 推理 |
| SQLite Browser | 数据库查看 |

### 1.3 环境变量

```bash
# 阿里百炼 API (必需，用于云端 LLM)
set BAILIAN_API_KEY=your_api_key_here

# SQLite 库路径 (Windows)
set SQLITE3_LIB_DIR=D:\WorkSpace\code\2026\HyperAssist\sqlite3-lib

# Rust 日志级别
set RUST_LOG=hyper_assist=debug,tauri=info

# Tauri 调试模式
set TAURI_DEBUG=1
```

## 二、服务端口

| 服务 | 端口 | 说明 |
|------|------|------|
| Vite Dev Server | 1420 | 前端开发服务器 |
| HTTP API | 3721 | Rust 后端 REST API |
| Ollama | 11434 | 本地 LLM 服务 (可选) |

## 三、启动方式

### 3.1 使用批处理脚本 (推荐)

```batch
:: 启动所有服务
scripts\start.bat

:: 重启所有服务 (会先杀掉现有进程)
scripts\restart.bat

:: 仅停止服务
scripts\stop.bat
```

### 3.2 手动启动

```powershell
# 1. 安装前端依赖 (首次)
npm install

# 2. 启动 Tauri 开发模式
npm run tauri:dev

# 或者使用 PowerShell 脚本
.\scripts\dev.ps1
```

### 3.3 仅启动前端 (Web 模式调试)

```powershell
# 启动 Vite 开发服务器
npm run dev
```

然后在浏览器访问 `http://localhost:1420`，前端会通过 HTTP API (`http://127.0.0.1:3721`) 与后端通信。

## 四、常见问题

### 4.1 Tokio Runtime 错误

**错误信息**:
```
thread 'main' panicked at 'there is no reactor running, must be called from the context of a Tokio 1.x runtime'
```

**原因**: `JobManager::spawn_worker` 在 Tauri setup 回调中调用 `tokio::spawn`，但此时没有 Tokio 运行时。

**解决方案**: 已修复。`spawn_worker` 现在在独立线程中创建自己的 Tokio 运行时。

### 4.2 SQLite 编译错误

**错误信息**:
```
error: linking with `link.exe` failed: exit code: 1181
note: LINK : fatal error LNK1181: cannot open input file 'sqlite3.lib'
```

**解决方案**:
1. 确保 `sqlite3-lib` 目录存在且包含 `sqlite3.lib`
2. 设置环境变量:
```batch
set SQLITE3_LIB_DIR=D:\WorkSpace\code\2026\HyperAssist\sqlite3-lib
```

### 4.3 端口被占用

```powershell
# 查看占用 1420 端口的进程
netstat -ano | findstr :1420

# 查看占用 3721 端口的进程
netstat -ano | findstr :3721

# 根据 PID 终止进程
taskkill /PID <pid> /F
```

### 4.4 LLM API 调用失败

**检查步骤**:
1. 确认环境变量 `BAILIAN_API_KEY` 已设置
2. 检查网络连接
3. 查看 API 响应日志

```powershell
# 测试 API 连接
curl http://127.0.0.1:3721/api/llm/availability
```

### 4.5 热更新不生效

1. 检查 Vite 开发服务器是否正常运行
2. 清除浏览器缓存
3. 重启 Tauri 开发模式

## 五、日志位置

| 日志类型 | 位置 |
|---------|------|
| Rust 控制台日志 | 终端输出 |
| 前端控制台日志 | 浏览器 DevTools |
| SQLite 数据库 | `%APPDATA%\com.hyperassist.app\hyper_assist.db` |

### 启用详细日志

```powershell
$env:RUST_LOG = "hyper_assist=trace,tauri=debug"
npm run tauri:dev
```

## 六、API 调试

### 6.1 健康检查

```bash
curl http://127.0.0.1:3721/api/health
```

### 6.2 获取 Entries

```bash
curl http://127.0.0.1:3721/api/entries
```

### 6.3 创建 Entry

```bash
curl -X POST http://127.0.0.1:3721/api/entries/create \
  -H "Content-Type: application/json" \
  -d '{"content": "测试内容", "security_level": 1}'
```

### 6.4 LLM 对话

```bash
curl -X POST http://127.0.0.1:3721/api/llm/chat \
  -H "Content-Type: application/json" \
  -d '{"prompt": "你好", "model": "qwen-max"}'
```

## 七、构建发布

```powershell
# 构建生产版本
npm run tauri:build

# 输出位置
# target/release/bundle/
```

## 八、项目架构图

查看完整架构图: [docs/architecture/index.html](./architecture/index.html)

在浏览器中打开即可查看交互式架构图。


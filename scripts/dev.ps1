# HyperAssist 开发启动脚本 (Windows PowerShell)

Write-Host "=== 启动 HyperAssist 开发服务器 ===" -ForegroundColor Cyan

# 设置环境变量
$env:RUST_LOG = "hyper_assist=debug,tauri=info"
$env:TAURI_DEBUG = "1"

# 启动开发服务器
Write-Host "启动 Tauri 开发服务器..." -ForegroundColor Yellow
npm run tauri:dev


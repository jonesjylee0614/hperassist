# HyperAssist 开发环境设置脚本 (Windows PowerShell)

Write-Host "=== HyperAssist 开发环境设置 ===" -ForegroundColor Cyan

# 检查 Node.js
Write-Host "`n检查 Node.js..." -ForegroundColor Yellow
$nodeVersion = node --version 2>$null
if ($nodeVersion) {
    Write-Host "Node.js 版本: $nodeVersion" -ForegroundColor Green
} else {
    Write-Host "请安装 Node.js >= 18: https://nodejs.org/" -ForegroundColor Red
    exit 1
}

# 检查 Rust
Write-Host "`n检查 Rust..." -ForegroundColor Yellow
$rustVersion = rustc --version 2>$null
if ($rustVersion) {
    Write-Host "Rust 版本: $rustVersion" -ForegroundColor Green
} else {
    Write-Host "请安装 Rust: https://rustup.rs/" -ForegroundColor Red
    exit 1
}

# 安装前端依赖
Write-Host "`n安装前端依赖..." -ForegroundColor Yellow
npm install
if ($LASTEXITCODE -ne 0) {
    Write-Host "前端依赖安装失败" -ForegroundColor Red
    exit 1
}

# 检查 Tauri CLI
Write-Host "`n检查 Tauri CLI..." -ForegroundColor Yellow
$tauriVersion = npx tauri --version 2>$null
if ($tauriVersion) {
    Write-Host "Tauri CLI 版本: $tauriVersion" -ForegroundColor Green
} else {
    Write-Host "安装 Tauri CLI..." -ForegroundColor Yellow
    npm install -g @tauri-apps/cli
}

Write-Host "`n=== 设置完成 ===" -ForegroundColor Cyan
Write-Host "运行 'npm run tauri:dev' 启动开发服务器" -ForegroundColor Green


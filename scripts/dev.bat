@echo off
setlocal enabledelayedexpansion

:: 切换到项目根目录
cd /d "%~dp0.."

:: 设置通用环境变量
set RUST_LOG=hyper_assist=debug,tauri=info
set TAURI_DEBUG=1
set SQLITE3_LIB_DIR=%cd%\sqlite3-lib

:: 解析参数
set CMD=%1
if "%CMD%"=="" set CMD=help

:: 路由到对应功能
if /i "%CMD%"=="help"     goto :show_help
if /i "%CMD%"=="-h"       goto :show_help
if /i "%CMD%"=="--help"   goto :show_help
if /i "%CMD%"=="/?"       goto :show_help
if /i "%CMD%"=="start"    goto :cmd_start
if /i "%CMD%"=="backend"  goto :cmd_backend
if /i "%CMD%"=="frontend" goto :cmd_frontend
if /i "%CMD%"=="watch"    goto :cmd_watch
if /i "%CMD%"=="stop"     goto :cmd_stop
if /i "%CMD%"=="restart"  goto :cmd_restart
if /i "%CMD%"=="status"   goto :cmd_status

echo [ERROR] Unknown command: %CMD%
echo Run 'dev.bat help' for usage
exit /b 1

:: ============================================================================
:: Help
:: ============================================================================
:show_help
echo.
echo +========================================================================+
echo ^|                      HyperAssist Dev Tool                              ^|
echo +========================================================================+
echo ^|  Usage: dev.bat [command]                                              ^|
echo +------------------------------------------------------------------------+
echo ^|  Commands:                                                             ^|
echo ^|    start     Start full dev environment (frontend + backend)          ^|
echo ^|    backend   Build and run backend only (HTTP API: 3721)              ^|
echo ^|    frontend  Start frontend only (requires backend running)           ^|
echo ^|    watch     Backend hot-reload (using cargo-watch)                   ^|
echo ^|    stop      Stop all HyperAssist processes                           ^|
echo ^|    restart   Restart services (stop + start)                          ^|
echo ^|    status    Show service status                                      ^|
echo ^|    help      Show this help                                           ^|
echo +------------------------------------------------------------------------+
echo ^|  Examples:                                                             ^|
echo ^|    dev.bat start      # Start full dev environment                    ^|
echo ^|    dev.bat backend    # Start backend only (for frontend dev)         ^|
echo ^|    dev.bat watch      # Backend hot-reload (for backend dev)          ^|
echo ^|    dev.bat stop       # Stop all services                             ^|
echo +------------------------------------------------------------------------+
echo ^|  Ports:                                                                ^|
echo ^|    Vite Dev Server: http://localhost:1420                              ^|
echo ^|    HTTP API:        http://127.0.0.1:3721                              ^|
echo +------------------------------------------------------------------------+
echo ^|  Tips:                                                                 ^|
echo ^|    - Frontend only: use 'dev.bat frontend' for fastest HMR            ^|
echo ^|    - Backend only:  use 'dev.bat watch' for auto-rebuild              ^|
echo ^|    - Full stack:    use 'dev.bat start' for complete env              ^|
echo +========================================================================+
echo.
exit /b 0

:: ============================================================================
:: Start (Full Tauri dev)
:: ============================================================================
:cmd_start
echo.
echo +========================================================================+
echo ^|           HyperAssist Full Dev Environment                            ^|
echo +------------------------------------------------------------------------+
echo ^|  Vite Dev Server: http://localhost:1420                               ^|
echo ^|  HTTP API:        http://127.0.0.1:3721                               ^|
echo +========================================================================+
echo.

echo [1/4] Checking environment variables...
if not defined BAILIAN_API_KEY (
    echo [WARN] BAILIAN_API_KEY not set, cloud LLM unavailable
) else (
    echo [OK] BAILIAN_API_KEY is set
)
echo [OK] SQLITE3_LIB_DIR = %SQLITE3_LIB_DIR%
echo [OK] RUST_LOG = %RUST_LOG%
echo.

echo [2/4] Checking dependencies...
if not exist "node_modules" (
    echo [!] node_modules not found, installing...
    call npm install
    if errorlevel 1 (
        echo [ERROR] npm install failed
        pause
        exit /b 1
    )
)
echo [OK] Node dependencies installed
echo.

echo [3/4] Checking port availability...
call :kill_port 1420
call :kill_port 3721
echo.

echo [4/4] Starting Tauri dev server...
echo =========================================================================
echo.

call npm run tauri:dev

echo.
echo [!] Service stopped
pause
exit /b 0

:: ============================================================================
:: Backend only
:: ============================================================================
:cmd_backend
echo.
echo +========================================================================+
echo ^|       HyperAssist Backend Dev Mode                                    ^|
echo +------------------------------------------------------------------------+
echo ^|  Build and run Rust backend only                                      ^|
echo ^|  HTTP API: http://127.0.0.1:3721                                      ^|
echo +========================================================================+
echo.

echo [1/2] Building backend...
cargo build --package hyper-assist
if errorlevel 1 (
    echo [ERROR] Build failed
    pause
    exit /b 1
)

echo.
echo [2/2] Starting backend service...
echo =========================================================================
target\debug\hyper-assist.exe
exit /b 0

:: ============================================================================
:: Frontend only
:: ============================================================================
:cmd_frontend
echo.
echo +========================================================================+
echo ^|       HyperAssist Frontend Dev Mode (Fast HMR)                        ^|
echo +------------------------------------------------------------------------+
echo ^|  Start Vite frontend server only                                      ^|
echo ^|  Frontend changes take effect immediately!                            ^|
echo ^|                                                                       ^|
echo ^|  Frontend: http://localhost:1420                                      ^|
echo ^|  Backend:  http://127.0.0.1:3721 (must be running)                    ^|
echo +========================================================================+
echo.

echo [1/2] Checking backend API...
powershell -Command "try { $r = Invoke-WebRequest -Uri 'http://127.0.0.1:3721/api/health' -UseBasicParsing -TimeoutSec 2; Write-Host '[OK] Backend API running' -ForegroundColor Green } catch { Write-Host '[WARN] Backend not running, start it first (dev.bat backend)' -ForegroundColor Yellow }"
echo.

echo [2/2] Starting Vite frontend server...
echo =========================================================================
npm run dev
exit /b 0

:: ============================================================================
:: Backend hot-reload (cargo-watch)
:: ============================================================================
:cmd_watch
echo.
echo +========================================================================+
echo ^|       HyperAssist Backend Hot-Reload (cargo-watch)                    ^|
echo +------------------------------------------------------------------------+
echo ^|  Watch file changes and auto-rebuild                                  ^|
echo ^|  About 3-5x faster than full tauri dev!                               ^|
echo +========================================================================+
echo.

:: Check if cargo-watch is installed
where cargo-watch >nul 2>&1
if errorlevel 1 (
    echo [!] cargo-watch not installed, installing...
    cargo install cargo-watch
)

echo.
echo [*] Watching src-tauri for changes, auto-rebuild...
echo     Press Ctrl+C to stop
echo =========================================================================
cargo watch -w src-tauri -x "run --package hyper-assist"
exit /b 0

:: ============================================================================
:: Stop services
:: ============================================================================
:cmd_stop
echo.
echo +========================================================================+
echo ^|           HyperAssist Stop Services                                   ^|
echo +========================================================================+
echo.

set KILLED=0

:: Kill hyper-assist.exe
echo [1/4] Checking HyperAssist process...
for /f "tokens=2" %%a in ('tasklist /fi "imagename eq hyper-assist.exe" /nh 2^>nul ^| findstr /i "hyper-assist"') do (
    echo [!] Killing: hyper-assist.exe PID: %%a
    taskkill /pid %%a /f >nul 2>&1
    set KILLED=1
)
if %KILLED%==0 echo [OK] No hyper-assist.exe running
set KILLED=0

:: Kill port 1420
echo.
echo [2/4] Checking Vite dev server port 1420...
call :kill_port 1420
set KILLED=0

:: Kill port 3721
echo.
echo [3/4] Checking HTTP API port 3721...
call :kill_port 3721
set KILLED=0

:: Kill cargo processes
echo.
echo [4/4] Checking build processes...
for /f "tokens=2" %%a in ('tasklist /fi "imagename eq cargo.exe" /nh 2^>nul ^| findstr /i "cargo"') do (
    echo [!] Killing cargo.exe PID: %%a
    taskkill /pid %%a /f >nul 2>&1
    set KILLED=1
)
if %KILLED%==0 echo [OK] No build processes running

echo.
echo =========================================================================
echo [OK] All HyperAssist processes stopped
echo.
exit /b 0

:: ============================================================================
:: Restart services
:: ============================================================================
:cmd_restart
echo.
echo +========================================================================+
echo ^|           HyperAssist Restart Services                                ^|
echo +========================================================================+
echo.

echo [Step 1/2] Stopping existing services...
echo -------------------------------------------------------------------------
call :cmd_stop

echo.
echo [Step 2/2] Starting services...
echo -------------------------------------------------------------------------

:: Wait 2 seconds for ports to be released
echo [*] Waiting for ports to be released...
timeout /t 2 /nobreak >nul

goto :cmd_start

:: ============================================================================
:: Status check
:: ============================================================================
:cmd_status
echo.
echo +========================================================================+
echo ^|           HyperAssist Service Status                                  ^|
echo +========================================================================+
echo.

echo [Process Status]
tasklist /fi "imagename eq hyper-assist.exe" /nh 2>nul | findstr /i "hyper-assist" >nul
if errorlevel 1 (
    echo   hyper-assist.exe: NOT RUNNING
) else (
    echo   hyper-assist.exe: RUNNING
)
echo.

echo [Port Status]
echo   Port 1420 Vite:
call :check_port_status 1420

echo   Port 3721 HTTP API:
call :check_port_status 3721
echo.

echo [API Health Check]
powershell -Command "try { $r = Invoke-WebRequest -Uri 'http://127.0.0.1:3721/api/health' -UseBasicParsing -TimeoutSec 2; Write-Host '  HTTP API: OK' -ForegroundColor Green } catch { Write-Host '  HTTP API: No Response' -ForegroundColor Red }"
echo.
exit /b 0

:: ============================================================================
:: Helper: Kill process on port
:: ============================================================================
:kill_port
setlocal
set TARGET_PORT=%~1
for /f "tokens=5" %%p in ('netstat -ano 2^>nul ^| findstr ":%TARGET_PORT% " ^| findstr "LISTENING"') do (
    echo [!] Port %TARGET_PORT% in use by PID %%p - killing...
    taskkill /pid %%p /f >nul 2>&1
)
endlocal
exit /b 0

:: ============================================================================
:: Helper: Check port status
:: ============================================================================
:check_port_status
setlocal
set TARGET_PORT=%~1
set FOUND=0
for /f "tokens=5" %%p in ('netstat -ano 2^>nul ^| findstr ":%TARGET_PORT% " ^| findstr "LISTENING"') do (
    echo     In use by PID %%p
    set FOUND=1
)
if %FOUND%==0 echo     Free
endlocal
exit /b 0

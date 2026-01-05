/**
 * API Bridge - 统一使用 HTTP API
 * 
 * 架构：无论 Tauri 桌面应用还是 Web 浏览器，都通过 HTTP API 与后端通信
 * 
 * 优点：
 * 1. 代码统一，行为一致
 * 2. 调试方便，热更新即时生效
 * 3. 符合现代桌面应用架构趋势
 */

// HTTP API 配置
const HTTP_API_BASE = 'http://127.0.0.1:3721'

// 类型定义
type ListenFn = <T>(event: string, handler: (event: { payload: T }) => void) => Promise<() => void>
type EmitFn = <T>(event: string, payload: T) => Promise<void>

interface WindowAPI {
  minimize: () => Promise<void>
  maximize: () => Promise<void>
  unmaximize: () => Promise<void>
  close: () => Promise<void>
  hide: () => Promise<void>
  show: () => Promise<void>
  setFocus: () => Promise<void>
  setTitle: (title: string) => Promise<void>
  setAlwaysOnTop: (value: boolean) => Promise<void>
  isMaximized: () => Promise<boolean>
  isMinimized: () => Promise<boolean>
  isVisible: () => Promise<boolean>
  startDragging: () => Promise<void>
  setSize: (size: { type: string; width: number; height: number }) => Promise<void>
  innerSize: () => Promise<{ width: number; height: number }>
}

// 检测是否在 Tauri 环境中（用于窗口操作）
const isTauri = () => {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window
}

// 缓存 Tauri Window API 引用（仅用于窗口操作）
let tauriCurrentWindow: WindowAPI | null = null
let tauriListen: ListenFn | null = null
let tauriEmit: EmitFn | null = null

/**
 * 动态导入 Tauri Window API（仅用于窗口控制，不用于数据通信）
 */
async function loadTauriWindowAPIs(): Promise<boolean> {
  if (!isTauri()) {
    return false
  }

  try {
    const [windowModule, eventModule] = await Promise.all([
      import('@tauri-apps/api/window'),
      import('@tauri-apps/api/event'),
    ])

    tauriCurrentWindow = windowModule.getCurrentWindow()
    tauriListen = eventModule.listen
    tauriEmit = eventModule.emit

    console.log('[Bridge] ✅ Tauri Window APIs loaded (for window control only)')
    return true
  } catch (error) {
    console.error('[Bridge] ❌ Failed to load Tauri Window APIs:', error)
    return false
  }
}

// 初始化状态
let initPromise: Promise<void> | null = null
let isTauriEnv = false
let isHttpApiAvailable = false

/**
 * 检查 HTTP API 是否可用
 */
async function checkHttpApiAvailability(): Promise<boolean> {
  try {
    const response = await fetch(`${HTTP_API_BASE}/api/health`, {
      method: 'GET',
      headers: { 'Content-Type': 'application/json' },
    })
    return response.ok
  } catch {
    return false
  }
}

/**
 * 确保 Bridge 已初始化
 */
async function ensureInitialized() {
  if (initPromise) {
    return initPromise
  }
  
  initPromise = (async () => {
    console.log('[Bridge] 开始初始化...')
    
    // 检查 Tauri 环境（用于窗口操作）
    isTauriEnv = await loadTauriWindowAPIs()
    
    // 检查 HTTP API 是否可用（无论什么环境都需要）
    isHttpApiAvailable = await checkHttpApiAvailability()
    console.log(`[Bridge] HTTP API available: ${isHttpApiAvailable}`)
    
    if (!isHttpApiAvailable) {
      console.error('[Bridge] ❌ HTTP API 不可用！请确保 Tauri 应用已启动 (HTTP API 运行在 http://127.0.0.1:3721)')
    }
    
    const mode = isTauriEnv ? 'Tauri (HTTP API)' : (isHttpApiAvailable ? 'Web (HTTP API)' : 'Web (无后端)')
    console.log(`[Bridge] 🚀 运行模式: ${mode}`)
  })()
  
  return initPromise
}

/**
 * HTTP API 调用函数
 */
async function httpInvoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  console.log('[HTTP API] invoke:', cmd, args)
  
  // 将 Tauri 命令映射到 HTTP API 路径
  const apiMapping: Record<string, { method: string; path: string; bodyKey?: string }> = {
    // Entry 命令
    'get_entries': { method: 'POST', path: '/api/entries', bodyKey: 'query' },
    'get_entry': { method: 'GET', path: '/api/entries/{id}' },
    'create_entry': { method: 'POST', path: '/api/entries/create', bodyKey: 'request' },
    'update_entry': { method: 'PUT', path: '/api/entries/{id}', bodyKey: 'request' },
    'delete_entry': { method: 'DELETE', path: '/api/entries/{id}' },
    // Task 命令
    'get_tasks': { method: 'POST', path: '/api/tasks', bodyKey: 'query' },
    'get_task': { method: 'GET', path: '/api/tasks/{id}' },
    'create_task': { method: 'POST', path: '/api/tasks/create', bodyKey: 'request' },
    'update_task': { method: 'PUT', path: '/api/tasks/{id}', bodyKey: 'request' },
    'delete_task': { method: 'DELETE', path: '/api/tasks/{id}' },
    'get_today_schedule': { method: 'GET', path: '/api/tasks/today' },
    // Settings 命令
    'get_settings': { method: 'GET', path: '/api/settings' },
    'save_settings': { method: 'POST', path: '/api/settings', bodyKey: 'settings' },
    // Search 命令
    'search': { method: 'POST', path: '/api/search', bodyKey: 'request' },
    // Insights 命令
    'get_insights': { method: 'GET', path: '/api/insights' },
    // LLM 命令 (旧 API)
    'chat_with_llm': { method: 'POST', path: '/api/llm/chat', bodyKey: 'request' },
    'check_llm_availability': { method: 'GET', path: '/api/llm/availability' },
    // Job 命令 (新异步系统)
    'submit_job': { method: 'POST', path: '/api/jobs', bodyKey: 'request' },
    'get_jobs': { method: 'GET', path: '/api/jobs' },
    'get_job': { method: 'GET', path: '/api/jobs/{job_id}' },
    'cancel_job': { method: 'POST', path: '/api/jobs/{job_id}/cancel' },
    'wait_for_job': { method: 'POST', path: '/api/jobs/{job_id}/wait' },
    'get_job_stats': { method: 'GET', path: '/api/jobs/stats' },
    // Skill 命令 (AI OS Skill 系统)
    'recognize_skill': { method: 'POST', path: '/api/skills/recognize', bodyKey: 'request' },
    'execute_skill': { method: 'POST', path: '/api/skills/execute', bodyKey: 'request' },
    'recognize_and_execute': { method: 'POST', path: '/api/skills/run' },
    'list_skills': { method: 'GET', path: '/api/skills' },
    'get_skill_detail': { method: 'GET', path: '/api/skills/{skill_id}' },
    'set_skill_enabled': { method: 'PUT', path: '/api/skills/{skill_id}/enabled' },
    'generate_skill_prompt': { method: 'POST', path: '/api/skills/prompt' },
    'get_skill_stats': { method: 'GET', path: '/api/skills/stats' },
    // AI Chat V2 (带会话管理) - 主要入口
    'ai_chat_v2': { method: 'POST', path: '/api/ai/chat/v2' },
    // FSM 命令 (新对话状态机)
    'fsm_classify_intent': { method: 'POST', path: '/api/fsm/intent/classify' },
    'fsm_execute_intent': { method: 'POST', path: '/api/fsm/intent/execute' },
    'fsm_clarify': { method: 'POST', path: '/api/fsm/clarify' },
    'fsm_manage_flow': { method: 'POST', path: '/api/fsm/flow' },
    'fsm_get_state': { method: 'GET', path: '/api/fsm/{session_id}' },
    'fsm_query_traces': { method: 'POST', path: '/api/fsm/traces' },
    // 健康检查
    'check_health': { method: 'GET', path: '/api/health' },
  }
  
  const mapping = apiMapping[cmd]
  if (!mapping) {
    throw new Error(`[HTTP API] 未知命令: ${cmd}`)
  }
  
  // 构建 URL
  let path = mapping.path
  if (path.includes('{id}') && args?.id) {
    path = path.replace('{id}', args.id as string)
  } else if (path.includes('{id}') && args && (args.request as Record<string, unknown>)?.id) {
    path = path.replace('{id}', (args.request as Record<string, unknown>).id as string)
  }
  // 处理 job_id 参数
  if (path.includes('{job_id}') && args?.job_id) {
    path = path.replace('{job_id}', args.job_id as string)
  }
  // 处理 session_id 参数
  if (path.includes('{session_id}') && args?.session_id) {
    path = path.replace('{session_id}', args.session_id as string)
  }
  // 处理 skill_id 参数
  if (path.includes('{skill_id}') && args?.skill_id) {
    path = path.replace('{skill_id}', args.skill_id as string)
  }
  
  const url = `${HTTP_API_BASE}${path}`
  
  // 准备请求体
  let body: string | undefined
  if (mapping.method !== 'GET' && mapping.method !== 'DELETE') {
    if (mapping.bodyKey && args) {
      body = JSON.stringify(args[mapping.bodyKey] || args)
    } else if (args) {
      body = JSON.stringify(args)
    }
  }
  
  // 发送请求
  const response = await fetch(url, {
    method: mapping.method,
    headers: {
      'Content-Type': 'application/json',
    },
    body,
  })
  
  if (!response.ok) {
    const errorText = await response.text()
    throw new Error(`HTTP API error: ${response.status} - ${errorText}`)
  }
  
  // 处理响应
  if (response.status === 204) {
    return undefined as T
  }
  
  const contentType = response.headers.get('content-type')
  if (contentType && contentType.includes('application/json')) {
    return await response.json() as T
  }
  
  return undefined as T
}

/**
 * 统一的 invoke 函数 - 通过 HTTP API 调用后端
 * 
 * 注意：参数格式使用 snake_case，与 Rust 后端保持一致
 */
export async function invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  await ensureInitialized()

  if (!isHttpApiAvailable) {
    throw new Error(`[Bridge] 无法调用 ${cmd}: HTTP API 不可用。请确保 Tauri 应用已启动。`)
  }

  console.log(`[Bridge] invoke: ${cmd}`, args ? JSON.stringify(args).substring(0, 200) : '(no args)')
  
  const result = await httpInvoke<T>(cmd, args)
  console.log(`[Bridge] result:`, typeof result === 'object' ? JSON.stringify(result).substring(0, 200) : result)
  
  return result
}

/**
 * 统一的 Window API
 */
export async function getWindow(): Promise<WindowAPI> {
  await ensureInitialized()

  if (isTauriEnv && tauriCurrentWindow) {
    return tauriCurrentWindow
  }
  
  // Web 环境下的 Window API（仅模拟，不影响数据）
  return {
    minimize: async () => console.log('[Bridge] window.minimize (Web 模式不支持)'),
    maximize: async () => console.log('[Bridge] window.maximize (Web 模式不支持)'),
    unmaximize: async () => console.log('[Bridge] window.unmaximize (Web 模式不支持)'),
    close: async () => console.log('[Bridge] window.close (Web 模式不支持)'),
    hide: async () => console.log('[Bridge] window.hide (Web 模式不支持)'),
    show: async () => console.log('[Bridge] window.show (Web 模式不支持)'),
    setFocus: async () => console.log('[Bridge] window.setFocus (Web 模式不支持)'),
    setTitle: async (title: string) => {
      document.title = title
    },
    setAlwaysOnTop: async () => console.log('[Bridge] window.setAlwaysOnTop (Web 模式不支持)'),
    isMaximized: async () => false,
    isMinimized: async () => false,
    isVisible: async () => true,
    startDragging: async () => console.log('[Bridge] window.startDragging (Web 模式不支持)'),
    setSize: async () => console.log('[Bridge] window.setSize (Web 模式不支持)'),
    innerSize: async () => ({ width: window.innerWidth, height: window.innerHeight }),
  }
}

// 事件监听存储（Web 模式下使用）
const webEventListeners = new Map<string, Set<(event: { payload: unknown }) => void>>()

/**
 * 统一的事件监听函数
 */
export async function listen<T>(
  event: string,
  handler: (event: { payload: T }) => void
): Promise<() => void> {
  await ensureInitialized()

  if (isTauriEnv && tauriListen) {
    return tauriListen<T>(event, handler)
  }
  
  // Web 模式下的事件监听
  if (!webEventListeners.has(event)) {
    webEventListeners.set(event, new Set())
  }
  webEventListeners.get(event)!.add(handler as (event: { payload: unknown }) => void)
  
  return () => {
    webEventListeners.get(event)?.delete(handler as (event: { payload: unknown }) => void)
  }
}

/**
 * 统一的事件发送函数
 */
export async function emit<T>(event: string, payload: T): Promise<void> {
  await ensureInitialized()

  if (isTauriEnv && tauriEmit) {
    return tauriEmit<T>(event, payload)
  }
  
  // Web 模式下的事件发送
  const handlers = webEventListeners.get(event)
  if (handlers) {
    handlers.forEach(handler => handler({ payload }))
  }
}

/**
 * 获取当前运行环境
 * 注意：无论什么环境，数据通信都使用 HTTP API
 */
export function getEnvironment(): 'tauri-http' | 'web-http' | 'no-backend' {
  if (isTauri() && isHttpApiAvailable) return 'tauri-http'
  if (isHttpApiAvailable) return 'web-http'
  return 'no-backend'
}

/**
 * 检查是否在 Tauri 环境（用于窗口控制等原生功能）
 */
export function isInTauri(): boolean {
  return isTauri()
}

/**
 * 强制刷新 HTTP API 可用性检查
 */
export async function refreshHttpApiStatus(): Promise<boolean> {
  isHttpApiAvailable = await checkHttpApiAvailability()
  console.log(`[Bridge] HTTP API status refreshed: ${isHttpApiAvailable}`)
  return isHttpApiAvailable
}

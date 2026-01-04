/**
 * 窗口控制功能
 * 
 * 架构说明：
 * - 数据通信：统一使用 HTTP API (localhost:3721)
 * - 窗口控制：Tauri 环境使用 Tauri Window API，Web 环境模拟
 */

import { ref, onMounted, shallowRef } from 'vue'
import { invoke, getWindow, listen, getEnvironment } from '@/api/bridge'

// 解除监听函数类型
type UnlistenFn = () => void

export function useTauri() {
  const appWindow = shallowRef<Awaited<ReturnType<typeof getWindow>> | null>(null)
  const isMaximized = ref(false)
  const isMinimized = ref(false)
  const isFocused = ref(true)
  const env = getEnvironment()
  // 统一使用 HTTP API，但窗口环境可能不同
  const environment = ref<'tauri-http' | 'web-http' | 'no-backend'>(env)

  // 初始化窗口引用
  async function initWindow() {
    if (!appWindow.value) {
      appWindow.value = await getWindow()
    }
    return appWindow.value
  }

  /**
   * 最小化窗口
   */
  async function minimize() {
    const win = await initWindow()
    await win.minimize()
  }

  /**
   * 最大化/还原窗口
   */
  async function toggleMaximize() {
    const win = await initWindow()
    if (await win.isMaximized()) {
      await win.unmaximize()
    } else {
      await win.maximize()
    }
  }

  /**
   * 关闭窗口
   */
  async function close() {
    const win = await initWindow()
    await win.close()
  }

  /**
   * 隐藏窗口（最小化到托盘）
   */
  async function hide() {
    const win = await initWindow()
    await win.hide()
  }

  /**
   * 显示窗口
   */
  async function show() {
    const win = await initWindow()
    await win.show()
    await win.setFocus()
  }

  /**
   * 设置窗口标题
   */
  async function setTitle(title: string) {
    const win = await initWindow()
    await win.setTitle(title)
  }

  /**
   * 设置窗口始终置顶
   */
  async function setAlwaysOnTop(alwaysOnTop: boolean) {
    const win = await initWindow()
    await win.setAlwaysOnTop(alwaysOnTop)
  }

  /**
   * 监听窗口状态变化
   */
  function setupWindowListeners() {
    let unlistenFocus: UnlistenFn | null = null
    let unlistenBlur: UnlistenFn | null = null

    onMounted(async () => {
      const win = await initWindow()
      
      // 监听窗口聚焦
      unlistenFocus = await listen('tauri://focus', () => {
        isFocused.value = true
      })

      // 监听窗口失焦
      unlistenBlur = await listen('tauri://blur', () => {
        isFocused.value = false
      })

      // 检查初始状态
      isMaximized.value = await win.isMaximized()
      isMinimized.value = await win.isMinimized()
    })

    return {
      cleanup: () => {
        unlistenFocus?.()
        unlistenBlur?.()
      },
    }
  }

  return {
    appWindow,
    isMaximized,
    isMinimized,
    isFocused,
    environment,
    minimize,
    toggleMaximize,
    close,
    hide,
    show,
    setTitle,
    setAlwaysOnTop,
    setupWindowListeners,
  }
}

/**
 * 调用 Tauri 命令的通用 hook
 * 自动支持 Tauri 和 Web 模式
 */
export function useTauriCommand<T, P = unknown>(commandName: string) {
  const data = ref<T | null>(null)
  const loading = ref(false)
  const error = ref<string | null>(null)

  async function execute(params?: P): Promise<T | null> {
    loading.value = true
    error.value = null
    
    try {
      const result = await invoke<T>(commandName, params as Record<string, unknown>)
      data.value = result
      return result
    } catch (e) {
      error.value = e instanceof Error ? e.message : `命令 ${commandName} 执行失败`
      console.error(`Failed to execute ${commandName}:`, e)
      return null
    } finally {
      loading.value = false
    }
  }

  function reset() {
    data.value = null
    loading.value = false
    error.value = null
  }

  return {
    data,
    loading,
    error,
    execute,
    reset,
  }
}

/**
 * 监听 Tauri 事件
 * 自动支持 Tauri 和 Web 模式
 */
export function useTauriEvent<T>(eventName: string, handler: (payload: T) => void) {
  let unlisten: UnlistenFn | null = null

  onMounted(async () => {
    unlisten = await listen<T>(eventName, (event) => {
      handler(event.payload)
    })
  })

  return {
    stop: () => {
      unlisten?.()
    },
  }
}

// 重新导出桥接层的 invoke 函数，方便直接使用
export { invoke } from '@/api/bridge'


/**
 * 全局热键管理
 * 支持 Tauri 和 Web 双模式
 */

import { ref, onUnmounted } from 'vue'
import { useSettingsStore } from '@/stores/settings'
import { isInTauri } from '@/api/bridge'

// 热键注册状态（用于 Web 模式）
const webHotkeyMap = new Map<string, (event: KeyboardEvent) => void>()

// 解析热键字符串为修饰键和按键
function parseHotkey(hotkey: string): { modifiers: string[], key: string } {
  const parts = hotkey.split('+')
  const key = parts.pop()?.toLowerCase() || ''
  return { modifiers: parts.map(m => m.toLowerCase()), key }
}

// Web 模式下的全局热键处理器
function webHotkeyHandler(event: KeyboardEvent) {
  webHotkeyMap.forEach((callback, hotkey) => {
    const { modifiers, key } = parseHotkey(hotkey)
    
    const matchModifiers = (
      (modifiers.includes('ctrl') || modifiers.includes('control')) === event.ctrlKey &&
      modifiers.includes('shift') === event.shiftKey &&
      modifiers.includes('alt') === event.altKey &&
      (modifiers.includes('meta') || modifiers.includes('super') || modifiers.includes('cmd')) === event.metaKey
    )
    
    const matchKey = event.key.toLowerCase() === key || event.code.toLowerCase() === `key${key}`
    
    // 特殊处理 Space 键
    const isSpace = key === 'space' && (event.key === ' ' || event.code === 'Space')
    
    if (matchModifiers && (matchKey || isSpace)) {
      event.preventDefault()
      callback(event)
    }
  })
}

// 初始化 Web 模式监听器
let webListenerInitialized = false
function initWebListener() {
  if (webListenerInitialized || typeof window === 'undefined') return
  window.addEventListener('keydown', webHotkeyHandler)
  webListenerInitialized = true
}

export function useHotkey() {
  const settingsStore = useSettingsStore()
  const isHotkeyRegistered = ref(false)
  const error = ref<string | null>(null)
  const inTauri = isInTauri()

  /**
   * 注册全局热键
   */
  async function registerGlobalHotkey() {
    const hotkey = settingsStore.settings.globalHotkey || 'Super+Space'
    
    if (inTauri) {
      // Tauri 模式
      try {
        const { register, isRegistered } = await import('@tauri-apps/plugin-global-shortcut')
        
        // 检查是否已注册
        const registered = await isRegistered(hotkey)
        if (registered) {
          isHotkeyRegistered.value = true
          return true
        }

        // 注册热键
        await register(hotkey, (event) => {
          if (event.state === 'Pressed') {
            settingsStore.toggleLauncher()
          }
        })
        
        isHotkeyRegistered.value = true
        error.value = null
        console.log(`[Tauri] Global hotkey registered: ${hotkey}`)
        return true
      } catch (e) {
        error.value = e instanceof Error ? e.message : '注册热键失败'
        console.error('Failed to register global hotkey:', e)
        return false
      }
    } else {
      // Web 模式 - 使用本地键盘事件
      initWebListener()
      webHotkeyMap.set(hotkey, () => {
        settingsStore.toggleLauncher()
      })
      isHotkeyRegistered.value = true
      console.log(`[Web] Global hotkey registered: ${hotkey} (注意：Web 模式下仅在页面聚焦时有效)`)
      return true
    }
  }

  /**
   * 注销全局热键
   */
  async function unregisterGlobalHotkey() {
    const hotkey = settingsStore.settings.globalHotkey || 'Super+Space'
    
    if (inTauri) {
      try {
        const { unregister } = await import('@tauri-apps/plugin-global-shortcut')
        await unregister(hotkey)
        isHotkeyRegistered.value = false
        console.log(`[Tauri] Global hotkey unregistered: ${hotkey}`)
        return true
      } catch (e) {
        console.error('Failed to unregister global hotkey:', e)
        return false
      }
    } else {
      webHotkeyMap.delete(hotkey)
      isHotkeyRegistered.value = false
      console.log(`[Web] Global hotkey unregistered: ${hotkey}`)
      return true
    }
  }

  /**
   * 更新热键
   */
  async function updateHotkey(newHotkey: string) {
    // 先注销旧的
    await unregisterGlobalHotkey()
    
    // 更新设置
    settingsStore.updateSetting('globalHotkey', newHotkey)
    
    // 注册新的
    return registerGlobalHotkey()
  }

  return {
    isHotkeyRegistered,
    error,
    registerGlobalHotkey,
    unregisterGlobalHotkey,
    updateHotkey,
  }
}

/**
 * 本地热键监听（组件内）
 */
export function useLocalHotkey(
  key: string,
  callback: (event: KeyboardEvent) => void,
  options: {
    ctrl?: boolean
    shift?: boolean
    alt?: boolean
    meta?: boolean
    preventDefault?: boolean
  } = {}
) {
  const handler = (event: KeyboardEvent) => {
    // 检查修饰键
    if (options.ctrl && !event.ctrlKey) return
    if (options.shift && !event.shiftKey) return
    if (options.alt && !event.altKey) return
    if (options.meta && !event.metaKey) return
    
    // 检查按键
    if (event.key.toLowerCase() !== key.toLowerCase()) return
    
    // 阻止默认行为
    if (options.preventDefault !== false) {
      event.preventDefault()
    }
    
    callback(event)
  }

  // 挂载时添加监听
  if (typeof window !== 'undefined') {
    window.addEventListener('keydown', handler)
  }

  // 组件卸载时移除监听
  onUnmounted(() => {
    if (typeof window !== 'undefined') {
      window.removeEventListener('keydown', handler)
    }
  })

  return {
    handler,
  }
}


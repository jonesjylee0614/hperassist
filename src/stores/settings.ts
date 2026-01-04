/**
 * Settings Store - 管理应用设置
 * 支持 Tauri 和 Web 双模式
 */

import { defineStore } from 'pinia'
import { ref, computed } from 'vue'
import { invoke } from '@/api/bridge'

export interface AppSettings {
  // 语言
  language: 'zh-CN' | 'en-US'
  fontSize: 'small' | 'medium' | 'large'
  
  // 快捷键
  globalHotkey: string
  launcherHotkey: string
  
  // 行为
  startOnBoot: boolean
  minimizeToTray: boolean
  showInTaskbar: boolean
  
  // 同步
  autoSync: boolean
  syncInterval: number  // 分钟
  
  // 隐私
  defaultSecurityLevel: number
  autoLockTimeout: number  // 分钟，0 表示不自动锁定
  
  // LLM 配置
  llmProvider: 'local' | 'bailian'
  // 百炼模型配置
  bailianModel: 'qwen-max' | 'qwen-plus' | 'qwen-turbo' | 'qwen-long'
  // Ollama 配置
  ollamaModel: string
  ollamaEndpoint: string
}

const defaultSettings: AppSettings = {
  language: 'zh-CN',
  fontSize: 'medium',
  globalHotkey: 'Super+Space',
  launcherHotkey: 'Ctrl+Shift+L',
  startOnBoot: false,
  minimizeToTray: true,
  showInTaskbar: true,
  autoSync: true,
  syncInterval: 5,
  defaultSecurityLevel: 1,
  autoLockTimeout: 30,
  llmProvider: 'bailian',  // 默认使用百炼
  bailianModel: 'qwen-max',  // 默认使用 qwen-max
  ollamaModel: 'qwen2.5:7b',  // 默认 Ollama 模型
  ollamaEndpoint: 'http://localhost:11434',  // 默认 Ollama 端点
}

export const useSettingsStore = defineStore('settings', () => {
  // State
  const settings = ref<AppSettings>({ ...defaultSettings })
  const loading = ref(false)
  const error = ref<string | null>(null)
  const initialized = ref(false)

  // Launcher 状态
  const launcherVisible = ref(false)
  
  // AI Command 窗口状态
  const aiCommandVisible = ref(false)

  // Getters
  const fontSizeClass = computed(() => {
    switch (settings.value.fontSize) {
      case 'small': return 'text-sm'
      case 'large': return 'text-lg'
      default: return 'text-base'
    }
  })

  // 当前 LLM 配置
  const currentLLMConfig = computed(() => ({
    provider: settings.value.llmProvider,
    model: settings.value.llmProvider === 'bailian' 
      ? settings.value.bailianModel 
      : settings.value.ollamaModel,
    endpoint: settings.value.llmProvider === 'local' 
      ? settings.value.ollamaEndpoint 
      : undefined,
  }))

  // Actions
  async function init() {
    if (initialized.value) return

    loading.value = true
    error.value = null

    try {
      // 从后端加载设置
      const stored = await invoke<AppSettings | null>('get_settings')
      if (stored) {
        settings.value = { ...defaultSettings, ...stored }
      } else {
        // 首次运行，使用默认设置并保存
        await saveSettings()
      }
      
      initialized.value = true
      
      // 应用深色主题
      applyTheme()
    } catch (e) {
      // 后端可能还没准备好，使用本地存储
      loadFromLocalStorage()
      error.value = e instanceof Error ? e.message : '加载设置失败'
      console.error('Failed to load settings:', e)
    } finally {
      loading.value = false
    }
  }

  function loadFromLocalStorage() {
    try {
      const stored = localStorage.getItem('appSettings')
      if (stored) {
        const parsed = JSON.parse(stored)
        settings.value = { ...defaultSettings, ...parsed }
      }
    } catch (e) {
      console.error('Failed to load settings from localStorage:', e)
    }
  }

  async function saveSettings() {
    try {
      await invoke('save_settings', { settings: settings.value })
      localStorage.setItem('appSettings', JSON.stringify(settings.value))
    } catch (e) {
      // 后端失败时保存到本地
      localStorage.setItem('appSettings', JSON.stringify(settings.value))
      console.error('Failed to save settings to backend:', e)
    }
  }

  function updateSetting<K extends keyof AppSettings>(key: K, value: AppSettings[K]) {
    settings.value[key] = value
    saveSettings()
  }

  function applyTheme() {
    // 始终使用深色主题
    document.documentElement.classList.add('dark')
  }

  function resetToDefaults() {
    settings.value = { ...defaultSettings }
    saveSettings()
    applyTheme()
  }

  // Launcher 控制
  function showLauncher() {
    launcherVisible.value = true
  }

  function hideLauncher() {
    launcherVisible.value = false
  }

  function toggleLauncher() {
    launcherVisible.value = !launcherVisible.value
  }
  
  // AI Command 窗口控制
  function showAICommand() {
    aiCommandVisible.value = true
  }

  function hideAICommand() {
    aiCommandVisible.value = false
  }

  function toggleAICommand() {
    aiCommandVisible.value = !aiCommandVisible.value
  }

  return {
    // State
    settings,
    loading,
    error,
    initialized,
    launcherVisible,
    aiCommandVisible,
    // Getters
    fontSizeClass,
    currentLLMConfig,
    // Actions
    init,
    loadFromLocalStorage,
    saveSettings,
    updateSetting,
    applyTheme,
    resetToDefaults,
    showLauncher,
    hideLauncher,
    toggleLauncher,
    showAICommand,
    hideAICommand,
    toggleAICommand,
  }
})

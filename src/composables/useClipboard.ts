/**
 * 剪贴板管理
 */

import { ref } from 'vue'
import { readText, writeText } from '@tauri-apps/plugin-clipboard-manager'

export function useClipboard() {
  const clipboardContent = ref<string>('')
  const error = ref<string | null>(null)
  const loading = ref(false)

  /**
   * 读取剪贴板内容
   */
  async function read() {
    loading.value = true
    error.value = null
    
    try {
      const content = await readText()
      clipboardContent.value = content || ''
      return clipboardContent.value
    } catch (e) {
      error.value = e instanceof Error ? e.message : '读取剪贴板失败'
      console.error('Failed to read clipboard:', e)
      return null
    } finally {
      loading.value = false
    }
  }

  /**
   * 写入剪贴板
   */
  async function write(text: string) {
    loading.value = true
    error.value = null
    
    try {
      await writeText(text)
      clipboardContent.value = text
      return true
    } catch (e) {
      error.value = e instanceof Error ? e.message : '写入剪贴板失败'
      console.error('Failed to write to clipboard:', e)
      return false
    } finally {
      loading.value = false
    }
  }

  /**
   * 复制文本到剪贴板（带提示）
   */
  async function copy(text: string, showNotification = true) {
    const success = await write(text)
    
    if (success && showNotification) {
      // TODO: 显示通知
      console.log('已复制到剪贴板')
    }
    
    return success
  }

  /**
   * 从剪贴板粘贴
   */
  async function paste() {
    return read()
  }

  return {
    clipboardContent,
    error,
    loading,
    read,
    write,
    copy,
    paste,
  }
}


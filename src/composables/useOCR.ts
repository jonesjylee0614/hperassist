/**
 * OCR 识别功能
 * 支持 Tauri 和 Web 双模式
 */

import { ref } from 'vue'
import { invoke } from '@/api/bridge'

export interface OCRResult {
  text: string
  confidence: number
  boundingBox?: {
    x: number
    y: number
    width: number
    height: number
  }
}

export function useOCR() {
  const result = ref<OCRResult | null>(null)
  const loading = ref(false)
  const error = ref<string | null>(null)

  /**
   * 从屏幕选区识别文字
   */
  async function recognizeFromScreen() {
    loading.value = true
    error.value = null
    result.value = null
    
    try {
      // 调用后端进行屏幕截图和 OCR
      const ocrResult = await invoke<OCRResult>('ocr_from_screen_selection')
      result.value = ocrResult
      return ocrResult
    } catch (e) {
      error.value = e instanceof Error ? e.message : 'OCR 识别失败'
      console.error('Failed to recognize from screen:', e)
      return null
    } finally {
      loading.value = false
    }
  }

  /**
   * 从图片文件识别文字
   */
  async function recognizeFromFile(filePath: string) {
    loading.value = true
    error.value = null
    result.value = null
    
    try {
      const ocrResult = await invoke<OCRResult>('ocr_from_file', { filePath })
      result.value = ocrResult
      return ocrResult
    } catch (e) {
      error.value = e instanceof Error ? e.message : 'OCR 识别失败'
      console.error('Failed to recognize from file:', e)
      return null
    } finally {
      loading.value = false
    }
  }

  /**
   * 从 Base64 图片识别文字
   */
  async function recognizeFromBase64(base64: string) {
    loading.value = true
    error.value = null
    result.value = null
    
    try {
      const ocrResult = await invoke<OCRResult>('ocr_from_base64', { base64 })
      result.value = ocrResult
      return ocrResult
    } catch (e) {
      error.value = e instanceof Error ? e.message : 'OCR 识别失败'
      console.error('Failed to recognize from base64:', e)
      return null
    } finally {
      loading.value = false
    }
  }

  /**
   * 清除结果
   */
  function clear() {
    result.value = null
    error.value = null
  }

  return {
    result,
    loading,
    error,
    recognizeFromScreen,
    recognizeFromFile,
    recognizeFromBase64,
    clear,
  }
}


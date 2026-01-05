/**
 * LLM Store - 管理 LLM 对话状态
 * 支持 Tauri 和 Web 双模式
 * 
 * 现已支持：
 * - Job 系统异步执行 LLM 调用，避免 UI 阻塞
 * - 会话管理，支持多轮对话
 * - 列表上下文，支持选择引用和分页
 */

import { defineStore } from 'pinia'
import { ref, computed } from 'vue'
import { invoke } from '@/api/bridge'
import type { LLMResponse } from '@/types'
import type { ListMeta, AIChatV2Response, FormAction } from '@/types/skill'

export interface ChatMessage {
  id: string
  role: 'user' | 'assistant' | 'system'
  content: string
  timestamp: number
  model?: string
  provider?: 'local' | 'cloud' | 'bailian'
  tokensUsed?: number
  /** 关联的 Job ID (使用 Job 系统时) */
  jobId?: string
  /** 是否正在等待 Job 完成 */
  pending?: boolean
  /** 附加数据（列表项、表单等） */
  data?: Record<string, unknown>
  /** 建议操作 */
  suggestions?: string[]
  /** 列表元数据 */
  listMeta?: ListMeta
  /** 表单动作 */
  formAction?: FormAction
}

export interface LLMConfig {
  provider: 'local' | 'cloud' | 'bailian' | 'auto'
  localModel: string
  cloudModel: string
  bailianModel: string
  temperature: number
  maxTokens: number
  ollamaEndpoint: string
  bailianEndpoint: string
  openaiApiKey?: string
  claudeApiKey?: string
  /** 是否使用 Job 系统 (默认 true) */
  useJobSystem?: boolean
}

export const useLLMStore = defineStore('llm', () => {
  // State
  const messages = ref<ChatMessage[]>([])
  const loading = ref(false)
  const error = ref<string | null>(null)
  const streaming = ref(false)
  const currentStreamContent = ref('')
  
  // 会话状态
  const sessionId = ref<string | null>(null)
  const listMeta = ref<ListMeta | null>(null)
  const currentFormAction = ref<FormAction | null>(null)
  
  const config = ref<LLMConfig>({
    provider: 'bailian',  // 默认使用百炼
    localModel: 'qwen2.5:7b',
    cloudModel: 'gpt-4o-mini',
    bailianModel: 'qwen-max',  // 默认使用 qwen-max
    temperature: 0.7,
    maxTokens: 2048,
    ollamaEndpoint: 'http://localhost:11434',
    bailianEndpoint: 'https://dashscope.aliyuncs.com/compatible-mode/v1',
    useJobSystem: true,  // 默认使用 Job 系统
  })

  const availableLocalModels = ref<string[]>([])
  const availableBailianModels = ref<string[]>([])
  const isLocalAvailable = ref(false)
  const isCloudAvailable = ref(false)
  const isBailianAvailable = ref(false)

  // Getters
  const lastMessage = computed(() => 
    messages.value.length > 0 
      ? messages.value[messages.value.length - 1] 
      : null
  )

  const userMessages = computed(() => 
    messages.value.filter(m => m.role === 'user')
  )

  const assistantMessages = computed(() => 
    messages.value.filter(m => m.role === 'assistant')
  )

  const totalTokensUsed = computed(() => 
    messages.value.reduce((sum, m) => sum + (m.tokensUsed || 0), 0)
  )

  const effectiveProvider = computed(() => {
    if (config.value.provider !== 'auto') {
      return config.value.provider
    }
    // 自动选择：优先百炼，百炼不可用则本地，本地不可用则云端
    if (isBailianAvailable.value) return 'bailian'
    if (isLocalAvailable.value) return 'local'
    return 'cloud'
  })

  // Actions
  
  /**
   * 发送消息到 AI (使用 AI Chat V2 API)
   * 支持会话管理和多轮对话
   */
  async function send(content: string, _context?: string[]): Promise<ChatMessage | null> {
    console.log('[LLMStore] send called, content:', content)
    
    if (!content.trim()) {
      console.log('[LLMStore] Empty content, returning null')
      return null
    }

    loading.value = true
    error.value = null

    // 添加用户消息
    const userMessage: ChatMessage = {
      id: crypto.randomUUID(),
      role: 'user',
      content,
      timestamp: Date.now(),
    }
    messages.value.push(userMessage)
    console.log('[LLMStore] User message added, total messages:', messages.value.length)

    try {
      // 使用 AI Chat V2 API（支持会话管理）
      const response = await invoke<AIChatV2Response>('ai_chat_v2', {
        input: content,
        useLlm: true,
        sessionId: sessionId.value,
      })
      
      console.log('[LLMStore] AI Chat V2 response:', response)
      
      // 更新会话 ID
      if (response.sessionId) {
        sessionId.value = response.sessionId
      }
      
      // 更新列表元数据
      if (response.listMeta) {
        listMeta.value = response.listMeta
      }
      
      // 更新表单动作
      currentFormAction.value = response.formAction || null
      
      // 创建助手消息
      const assistantMessage: ChatMessage = {
        id: crypto.randomUUID(),
        role: 'assistant',
        content: response.message,
        timestamp: Date.now(),
        data: response.data,
        suggestions: response.suggestions,
        listMeta: response.listMeta,
        formAction: response.formAction,
      }
      messages.value.push(assistantMessage)
      
      return assistantMessage
    } catch (e) {
      error.value = e instanceof Error ? e.message : 'AI 调用失败'
      console.error('[LLMStore] Failed to chat:', e)
      
      // 移除失败的用户消息
      messages.value = messages.value.filter(m => m.id !== userMessage.id)
      
      return null
    } finally {
      loading.value = false
    }
  }

  /**
   * 发送消息到 LLM（使用 Job 系统，用于复杂对话）
   * 支持两种模式：
   * 1. Job 系统 (默认): 异步提交，UI 不阻塞，通过轮询获取结果
   * 2. 直接调用: 同步等待响应
   */
  async function sendWithLLM(content: string, context?: string[]) {
    console.log('[LLMStore] sendWithLLM called, content:', content)
    
    if (!content.trim()) {
      console.log('[LLMStore] Empty content, returning null')
      return null
    }

    loading.value = true
    error.value = null

    // 根据 provider 选择模型
    let model = config.value.cloudModel
    if (effectiveProvider.value === 'local') {
      model = config.value.localModel
    } else if (effectiveProvider.value === 'bailian') {
      model = config.value.bailianModel
    }
    
    console.log('[LLMStore] Using provider:', effectiveProvider.value, 'model:', model)

    // 添加用户消息
    const userMessage: ChatMessage = {
      id: crypto.randomUUID(),
      role: 'user',
      content,
      timestamp: Date.now(),
    }
    messages.value.push(userMessage)
    console.log('[LLMStore] User message added, total messages:', messages.value.length)

    // 根据配置选择是否使用 Job 系统
    if (config.value.useJobSystem) {
      console.log('[LLMStore] Using Job system')
      return sendWithJob(userMessage, content, context, model)
    } else {
      console.log('[LLMStore] Using direct call')
      return sendDirect(userMessage, content, context, model)
    }
  }

  /**
   * 使用 Job 系统发送 (异步，不阻塞 UI)
   */
  async function sendWithJob(
    userMessage: ChatMessage,
    content: string,
    context: string[] | undefined,
    model: string
  ): Promise<ChatMessage | null> {
    console.log('[LLMStore] sendWithJob started')
    try {
      // 创建占位的助手消息 (显示加载状态)
      const assistantMessage: ChatMessage = {
        id: crypto.randomUUID(),
        role: 'assistant',
        content: '',
        timestamp: Date.now(),
        model,
        provider: effectiveProvider.value as 'local' | 'cloud' | 'bailian',
        pending: true,
      }
      messages.value.push(assistantMessage)
      console.log('[LLMStore] Assistant placeholder added, total messages:', messages.value.length)

      // 构建 Job 请求 - 使用 snake_case 与 Rust 保持一致
      const jobRequest = {
        job_type: {
          type: 'llm_chat',
          prompt: content,
          context: context || null,  // 确保 undefined 转为 null
          max_tokens: config.value.maxTokens,
          temperature: config.value.temperature,
          provider: effectiveProvider.value,
          model,
        },
        priority: 'High' as const  // PascalCase 与 Rust enum 保持一致
      }

      // 提交 Job
      console.log('[LLMStore] Submitting job with request:', JSON.stringify(jobRequest))
      const jobResponse = await invoke<{ job_id: string }>('submit_job', {
        request: jobRequest
      })
      console.log('[LLMStore] Job submitted, job_id:', jobResponse.job_id)

      assistantMessage.jobId = jobResponse.job_id

      // 轮询等待 Job 完成
      console.log('[LLMStore] Polling job result...')
      const result = await pollJobResult(jobResponse.job_id, assistantMessage)
      console.log('[LLMStore] Job completed, result:', result?.content?.substring(0, 50))
      
      return result
    } catch (e) {
      error.value = e instanceof Error ? e.message : 'LLM 调用失败'
      console.error('[LLMStore] Failed to chat with LLM (Job):', e)
      console.error('[LLMStore] Error details:', JSON.stringify(e, null, 2))
      
      // 移除失败的用户消息和占位消息
      messages.value = messages.value.filter(m => m.id !== userMessage.id && !m.pending)
      console.log('[LLMStore] Removed failed messages, remaining:', messages.value.length)
      
      return null
    } finally {
      loading.value = false
      console.log('[LLMStore] sendWithJob finished, loading:', loading.value)
    }
  }

  /**
   * 轮询 Job 结果
   * 
   * Job 系统使用 snake_case (job_id, current_step 等)
   * LLM 响应使用 camelCase (tokensUsed, finishReason 等)
   */
  async function pollJobResult(jobId: string, assistantMessage: ChatMessage): Promise<ChatMessage | null> {
    const maxAttempts = 240  // 最多 2 分钟
    const intervalMs = 500

    for (let i = 0; i < maxAttempts; i++) {
      try {
        // Job 系统响应结构 (snake_case)
        // 注意：result 内部是 LLMResponse，使用 camelCase
        const job = await invoke<{
          id: string
          status: string
          result?: {
            content: string
            model: string
            provider: string
            tokensUsed: { prompt: number; completion: number; total: number }  // camelCase
            finishReason: string  // camelCase
          }
          error?: string
          progress?: { current_step?: string; percentage?: number }  // snake_case
        }>('get_job', { job_id: jobId })

        console.log('[LLMStore] Poll job response:', JSON.stringify({ 
          id: job?.id, 
          status: job?.status, 
          hasResult: !!job?.result,
          resultKeys: job?.result ? Object.keys(job.result) : [],
          hasError: !!job?.error,
          progress: job?.progress
        }))

        // 更新进度显示
        if (job?.progress?.current_step) {
          assistantMessage.content = `⏳ ${job.progress.current_step}`
        }

        if (job?.status === 'done' && job.result) {
          // Job 完成 - LLMResponse 使用 camelCase
          assistantMessage.content = job.result.content
          assistantMessage.model = job.result.model
          assistantMessage.provider = job.result.provider as 'local' | 'cloud' | 'bailian'
          assistantMessage.tokensUsed = job.result.tokensUsed?.total ?? 0
          assistantMessage.pending = false
          return assistantMessage
        } else if (job?.status === 'failed') {
          throw new Error(job.error || 'Job 执行失败')
        } else if (job?.status === 'cancelled') {
          throw new Error('Job 已取消')
        }

        // 继续等待
        await new Promise(resolve => setTimeout(resolve, intervalMs))
      } catch (e) {
        console.error('[LLMStore] Error polling job:', e)
        throw e
      }
    }

    throw new Error('LLM 响应超时')
  }

  /**
   * 直接调用 LLM (同步，会阻塞)
   * LLMRequest 使用 camelCase (maxTokens 等)
   */
  async function sendDirect(
    userMessage: ChatMessage,
    content: string,
    context: string[] | undefined,
    model: string
  ): Promise<ChatMessage | null> {
    try {
      // LLMRequest 使用 camelCase
      const request = {
        prompt: content,
        context: context || undefined,
        maxTokens: config.value.maxTokens,  // camelCase
        temperature: config.value.temperature,
        provider: effectiveProvider.value,
        model,
      }

      const response = await invoke<LLMResponse>('chat_with_llm', { request })

      // LLMResponse 使用 camelCase
      const assistantMessage: ChatMessage = {
        id: crypto.randomUUID(),
        role: 'assistant',
        content: response.content,
        timestamp: Date.now(),
        model: response.model,
        provider: response.provider,
        tokensUsed: response.tokens_used?.total ?? 0,  // 兼容两种格式
      }
      messages.value.push(assistantMessage)

      return assistantMessage
    } catch (e) {
      error.value = e instanceof Error ? e.message : 'LLM 调用失败'
      console.error('[LLMStore] Failed to chat with LLM:', e)
      
      // 移除失败的用户消息
      messages.value = messages.value.filter(m => m.id !== userMessage.id)
      
      return null
    } finally {
      loading.value = false
    }
  }

  async function checkAvailability() {
    try {
      const status = await invoke<{
        localAvailable: boolean
        cloudAvailable: boolean
        bailianAvailable: boolean
        localModels: string[]
        bailianModels: string[]
      }>('check_llm_availability')
      
      isLocalAvailable.value = status.localAvailable
      isCloudAvailable.value = status.cloudAvailable
      isBailianAvailable.value = status.bailianAvailable
      availableLocalModels.value = status.localModels
      availableBailianModels.value = status.bailianModels
    } catch (e) {
      console.error('Failed to check LLM availability:', e)
    }
  }

  function setConfig(newConfig: Partial<LLMConfig>) {
    config.value = { ...config.value, ...newConfig }
    saveConfig()
  }

  function saveConfig() {
    localStorage.setItem('llmConfig', JSON.stringify(config.value))
  }

  function loadConfig() {
    try {
      const stored = localStorage.getItem('llmConfig')
      if (stored) {
        const parsed = JSON.parse(stored)
        config.value = { ...config.value, ...parsed }
      }
    } catch (e) {
      console.error('Failed to load LLM config:', e)
    }
  }

  function clearMessages() {
    messages.value = []
    // 清除会话时也清除会话 ID，开始新会话
    sessionId.value = null
    listMeta.value = null
    currentFormAction.value = null
  }

  function removeMessage(id: string) {
    messages.value = messages.value.filter(m => m.id !== id)
  }

  /**
   * P2-3: 直接添加消息（用于表单提交后显示结果）
   */
  function addMessage(message: ChatMessage) {
    messages.value.push(message)
  }

  function reset() {
    messages.value = []
    loading.value = false
    error.value = null
    streaming.value = false
    currentStreamContent.value = ''
    sessionId.value = null
    listMeta.value = null
    currentFormAction.value = null
  }

  /**
   * 开始新会话
   */
  function newSession() {
    sessionId.value = null
    listMeta.value = null
    currentFormAction.value = null
    // 不清空消息，保留历史记录
  }

  /**
   * 获取当前会话 ID
   */
  function getSessionId(): string | null {
    return sessionId.value
  }

  /**
   * 检查是否有活跃的列表上下文
   */
  function hasListContext(): boolean {
    return listMeta.value !== null && listMeta.value.selectable
  }

  /**
   * 清除列表上下文
   */
  function clearListContext() {
    listMeta.value = null
  }

  // 初始化
  loadConfig()

  return {
    // State
    messages,
    loading,
    error,
    streaming,
    currentStreamContent,
    config,
    availableLocalModels,
    availableBailianModels,
    isLocalAvailable,
    isCloudAvailable,
    isBailianAvailable,
    // 会话状态
    sessionId,
    listMeta,
    currentFormAction,
    // Getters
    lastMessage,
    userMessages,
    assistantMessages,
    totalTokensUsed,
    effectiveProvider,
    // Actions
    send,
    sendWithLLM,
    checkAvailability,
    setConfig,
    saveConfig,
    loadConfig,
    clearMessages,
    removeMessage,
    addMessage,
    reset,
    newSession,
    getSessionId,
    hasListContext,
    clearListContext,
  }
})


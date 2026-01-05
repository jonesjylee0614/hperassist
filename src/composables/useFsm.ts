/**
 * FSM 状态机组合式函数
 * 
 * 提供与 FSM 后端交互的功能
 */
import { ref } from 'vue'
import { invoke } from '@/api/bridge'
import type {
  ClassifyIntentResponse,
  ExecuteIntentResponse,
  ClarifyResponse,
  FlowStateRequest,
  FlowStateResponse,
  FsmStateResponse,
  TraceQueryRequest,
  TraceResponse,
  ClarificationInfo,
  ConfirmationInfo,
  FlowInfo,
  IntentPayload,
  ConversationState,
} from '@/types'

export function useFsm(sessionId?: string) {
  // 状态
  const currentState = ref<ConversationState>('Idle')
  const mode = ref<'chat' | 'os_control' | 'flow'>('chat')
  const activeFlow = ref<FlowInfo | null>(null)
  const lastIntent = ref<IntentPayload | null>(null)
  const lastTraceId = ref<string | null>(null)
  
  // UI 状态
  const loading = ref(false)
  const error = ref<string | null>(null)
  const showClarification = ref(false)
  const showConfirmation = ref(false)
  const pendingClarification = ref<ClarificationInfo | null>(null)
  const pendingConfirmation = ref<ConfirmationInfo | null>(null)
  const pendingIntent = ref<IntentPayload | null>(null)

  // 会话 ID
  const activeSessionId = ref(sessionId || generateSessionId())

  /**
   * 生成会话 ID
   */
  function generateSessionId(): string {
    return `session_${Date.now()}_${Math.random().toString(36).substr(2, 9)}`
  }

  /**
   * 分类意图
   */
  async function classifyIntent(
    input: string,
    context?: { recentMessages?: string[]; activeFlowId?: string }
  ): Promise<ClassifyIntentResponse> {
    loading.value = true
    error.value = null

    try {
      // 使用 snake_case 键名以匹配 Rust 后端
      const request = {
        session_id: activeSessionId.value,
        input,
        context: context ? {
          recent_messages: context.recentMessages || [],
          active_flow_id: context.activeFlowId,
          last_intent: lastIntent.value?.domain,
        } : undefined,
      }

      const rawResponse = await invoke<any>('fsm_classify_intent', request)
      
      // 处理 snake_case 响应（HTTP API 返回 snake_case）
      const response: ClassifyIntentResponse = {
        success: rawResponse.success,
        result: rawResponse.result,
        needsDisambiguation: rawResponse.needs_disambiguation ?? rawResponse.needsDisambiguation ?? false,
        clarification: rawResponse.clarification ? {
          question: rawResponse.clarification.question,
          options: rawResponse.clarification.options,
          defaultOption: rawResponse.clarification.default_option ?? rawResponse.clarification.defaultOption,
          clarificationType: rawResponse.clarification.clarification_type ?? rawResponse.clarification.clarificationType,
        } : undefined,
        traceId: rawResponse.trace_id ?? rawResponse.traceId,
        error: rawResponse.error,
      }
      
      lastTraceId.value = response.traceId || null
      
      if (response.needsDisambiguation && response.clarification) {
        pendingClarification.value = response.clarification
        showClarification.value = true
      }

      if (response.result) {
        lastIntent.value = {
          domain: response.result.domain,
          action: response.result.action,
          object: response.result.object,
          slots: response.result.slots as Record<string, unknown>,
          confidence: response.result.confidence,
        }
      }

      return response
    } catch (e) {
      error.value = e instanceof Error ? e.message : String(e)
      throw e
    } finally {
      loading.value = false
    }
  }

  /**
   * 执行意图
   */
  async function executeIntent(
    intent: IntentPayload,
    confirmed = false
  ): Promise<ExecuteIntentResponse> {
    loading.value = true
    error.value = null

    try {
      // 使用 snake_case 键名以匹配 Rust 后端
      const request = {
        session_id: activeSessionId.value,
        intent,
        confirmed,
      }

      const response = await invoke<ExecuteIntentResponse>('fsm_execute_intent', request)

      if (response.requiresConfirmation && response.confirmation) {
        pendingConfirmation.value = response.confirmation
        pendingIntent.value = intent
        showConfirmation.value = true
      }

      return response
    } catch (e) {
      error.value = e instanceof Error ? e.message : String(e)
      throw e
    } finally {
      loading.value = false
    }
  }

  /**
   * 提交澄清回复
   */
  async function submitClarification(
    clarificationId: string,
    response: string,
    selectedOption?: number
  ): Promise<ClarifyResponse> {
    loading.value = true
    error.value = null

    try {
      // 使用 snake_case 键名以匹配 Rust 后端
      const request = {
        session_id: activeSessionId.value,
        clarification_id: clarificationId,
        response,
        selected_option: selectedOption,
      }

      const result = await invoke<ClarifyResponse>('fsm_clarify', request)

      showClarification.value = false
      pendingClarification.value = null

      if (result.needsMoreInfo && result.nextClarification) {
        pendingClarification.value = result.nextClarification
        showClarification.value = true
      }

      if (result.resolvedIntent) {
        lastIntent.value = result.resolvedIntent
      }

      return result
    } catch (e) {
      error.value = e instanceof Error ? e.message : String(e)
      throw e
    } finally {
      loading.value = false
    }
  }

  /**
   * 取消澄清
   */
  function cancelClarification() {
    showClarification.value = false
    pendingClarification.value = null
  }

  /**
   * 确认执行
   */
  async function confirmExecution(): Promise<ExecuteIntentResponse | null> {
    if (!pendingIntent.value) return null

    showConfirmation.value = false
    const intent = pendingIntent.value
    pendingIntent.value = null
    pendingConfirmation.value = null

    return executeIntent(intent, true)
  }

  /**
   * 取消确认
   */
  function cancelConfirmation() {
    showConfirmation.value = false
    pendingConfirmation.value = null
    pendingIntent.value = null
  }

  /**
   * 管理 Flow 状态
   */
  async function manageFlow(action: FlowStateRequest['action']): Promise<FlowStateResponse> {
    loading.value = true
    error.value = null

    try {
      // 使用 snake_case 键名以匹配 Rust 后端
      const request = {
        session_id: activeSessionId.value,
        action,
      }

      const response = await invoke<FlowStateResponse>('fsm_manage_flow', request)
      
      activeFlow.value = response.flow || null

      return response
    } catch (e) {
      error.value = e instanceof Error ? e.message : String(e)
      throw e
    } finally {
      loading.value = false
    }
  }

  /**
   * 取消当前 Flow
   */
  async function cancelFlow(): Promise<void> {
    await manageFlow({ type: 'cancel' })
  }

  /**
   * Flow 后退一步
   */
  async function stepBackFlow(): Promise<void> {
    await manageFlow({ type: 'step_back' })
  }

  /**
   * 提交 Flow 槽位
   */
  async function submitFlowSlot(slotName: string, value: unknown): Promise<void> {
    await manageFlow({ type: 'submit_slot', slotName, value })
  }

  /**
   * 获取 FSM 状态
   */
  async function getFsmState(): Promise<FsmStateResponse> {
    loading.value = true
    error.value = null

    try {
      const response = await invoke<FsmStateResponse>('fsm_get_state', {
        session_id: activeSessionId.value,
      })

      currentState.value = response.currentState
      mode.value = response.mode
      activeFlow.value = response.activeFlow || null
      lastIntent.value = response.lastIntent || null

      return response
    } catch (e) {
      error.value = e instanceof Error ? e.message : String(e)
      throw e
    } finally {
      loading.value = false
    }
  }

  /**
   * 查询 Trace
   */
  async function queryTraces(query?: Partial<TraceQueryRequest>): Promise<TraceResponse> {
    loading.value = true
    error.value = null

    try {
      // 使用 snake_case 键名以匹配 Rust 后端
      const request = {
        session_id: query?.sessionId || activeSessionId.value,
        trace_id: query?.traceId,
        start_time: query?.startTime,
        end_time: query?.endTime,
        limit: query?.limit || 50,
      }

      return await invoke<TraceResponse>('fsm_query_traces', request)
    } catch (e) {
      error.value = e instanceof Error ? e.message : String(e)
      throw e
    } finally {
      loading.value = false
    }
  }

  /**
   * 一站式处理用户输入
   * 
   * 自动处理意图分类、澄清、确认等流程
   */
  async function processInput(input: string): Promise<{
    success: boolean
    message: string
    needsClarification: boolean
    needsConfirmation: boolean
    result?: ExecuteIntentResponse
  }> {
    // 1. 分类意图
    const classifyResult = await classifyIntent(input)

    if (!classifyResult.success) {
      return {
        success: false,
        message: classifyResult.error || '意图识别失败',
        needsClarification: false,
        needsConfirmation: false,
      }
    }

    // 2. 如果需要澄清，等待用户响应
    if (classifyResult.needsDisambiguation) {
      return {
        success: true,
        message: classifyResult.clarification?.question || '请提供更多信息',
        needsClarification: true,
        needsConfirmation: false,
      }
    }

    // 3. 执行意图
    if (classifyResult.result) {
      const intent: IntentPayload = {
        domain: classifyResult.result.domain,
        action: classifyResult.result.action,
        object: classifyResult.result.object,
        slots: classifyResult.result.slots as Record<string, unknown>,
        confidence: classifyResult.result.confidence,
      }

      const execResult = await executeIntent(intent)

      // 4. 如果需要确认，等待用户响应
      if (execResult.requiresConfirmation) {
        return {
          success: true,
          message: execResult.confirmation?.message || '请确认操作',
          needsClarification: false,
          needsConfirmation: true,
          result: execResult,
        }
      }

      return {
        success: execResult.success,
        message: execResult.result?.message || execResult.error || '操作完成',
        needsClarification: false,
        needsConfirmation: false,
        result: execResult,
      }
    }

    return {
      success: false,
      message: '无法识别意图',
      needsClarification: false,
      needsConfirmation: false,
    }
  }

  // 返回状态和方法
  return {
    // 状态
    currentState,
    mode,
    activeFlow,
    lastIntent,
    lastTraceId,
    loading,
    error,
    sessionId: activeSessionId,

    // UI 状态
    showClarification,
    showConfirmation,
    pendingClarification,
    pendingConfirmation,

    // 方法
    classifyIntent,
    executeIntent,
    submitClarification,
    cancelClarification,
    confirmExecution,
    cancelConfirmation,
    manageFlow,
    cancelFlow,
    stepBackFlow,
    submitFlowSlot,
    getFsmState,
    queryTraces,
    processInput,
  }
}


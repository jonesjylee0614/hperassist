/**
 * FSM (有限状态机) 相关类型定义
 */

// ============================================================================
// 意图相关类型
// ============================================================================

/** 意图分类结果 */
export interface ClassifyResult {
  domain: string
  action: string
  object?: string
  slots: Record<string, unknown>
  confidence: number
  needsDisambiguation: boolean
  disambiguationReasons: string[]
  rawLlmResponse?: string
}

/** 意图分类请求 */
export interface ClassifyIntentRequest {
  sessionId: string
  input: string
  context?: ConversationContext
}

/** 会话上下文 */
export interface ConversationContext {
  recentMessages: string[]
  activeFlowId?: string
  lastIntent?: string
}

/** 意图分类响应 */
export interface ClassifyIntentResponse {
  success: boolean
  result?: ClassifyResult
  needsDisambiguation: boolean
  clarification?: ClarificationInfo
  traceId?: string
  error?: string
}

// ============================================================================
// 澄清相关类型
// ============================================================================

/** 澄清信息 */
export interface ClarificationInfo {
  question: string
  options: string[]
  defaultOption?: number
  clarificationType: string
}

/** 澄清请求 */
export interface ClarifyRequest {
  sessionId: string
  clarificationId: string
  response: string
  selectedOption?: number
}

/** 澄清响应 */
export interface ClarifyResponse {
  success: boolean
  resolvedIntent?: IntentPayload
  needsMoreInfo: boolean
  nextClarification?: ClarificationInfo
  error?: string
}

// ============================================================================
// 执行相关类型
// ============================================================================

/** 意图载荷 */
export interface IntentPayload {
  domain: string
  action: string
  object?: string
  slots: Record<string, unknown>
  confidence: number
}

/** 执行意图请求 */
export interface ExecuteIntentRequest {
  sessionId: string
  intent: IntentPayload
  confirmed: boolean
}

/** 执行响应 */
export interface ExecuteIntentResponse {
  success: boolean
  requiresConfirmation: boolean
  confirmation?: ConfirmationInfo
  result?: ExecutionResultInfo
  error?: string
}

/** 确认信息 */
export interface ConfirmationInfo {
  riskLevel: 'low' | 'medium' | 'high' | 'critical'
  message: string
  changesSummary: string[]
}

/** 执行结果信息 */
export interface ExecutionResultInfo {
  effectIds: string[]
  message: string
  data?: unknown
}

// ============================================================================
// Flow 相关类型
// ============================================================================

/** Flow 动作类型 */
export type FlowAction = 
  | { type: 'get_current' }
  | { type: 'cancel' }
  | { type: 'step_back' }
  | { type: 'submit_slot'; slotName: string; value: unknown }

/** Flow 状态请求 */
export interface FlowStateRequest {
  sessionId: string
  action: FlowAction
}

/** Flow 状态响应 */
export interface FlowStateResponse {
  success: boolean
  flow?: FlowInfo
  error?: string
}

/** Flow 信息 */
export interface FlowInfo {
  flowId: string
  flowType: string
  currentStep: number
  totalSteps: number
  collectedSlots: Record<string, unknown>
  missingSlots: string[]
  expiresAt?: number
}

// ============================================================================
// FSM 状态类型
// ============================================================================

/** FSM 状态 */
export type ConversationState = 
  | 'Idle'
  | 'IntentClassify'
  | 'Disambiguate'
  | 'Plan'
  | 'Execute'
  | 'Confirm'

/** FSM 状态响应 */
export interface FsmStateResponse {
  success: boolean
  sessionId: string
  currentState: ConversationState
  mode: 'chat' | 'os_control' | 'flow'
  activeFlow?: FlowInfo
  lastIntent?: IntentPayload
}

// ============================================================================
// Trace 相关类型
// ============================================================================

/** Trace 查询请求 */
export interface TraceQueryRequest {
  sessionId?: string
  traceId?: string
  startTime?: number
  endTime?: number
  limit?: number
}

/** Trace 摘要信息 */
export interface TraceSummaryInfo {
  traceId: string
  sessionId: string
  startTime: number
  endTime?: number
  durationMs?: number
  eventCount: number
}

/** Trace 响应 */
export interface TraceResponse {
  success: boolean
  traces: TraceSummaryInfo[]
  detail?: unknown
  error?: string
}

/** Trace 事件类型 */
export type TraceEventType = 
  | 'user_input'
  | 'intent_classified'
  | 'fsm_transition'
  | 'clarification_sent'
  | 'user_clarified'
  | 'plan_generated'
  | 'effect_executed'
  | 'effect_rolled_back'
  | 'response_sent'
  | 'error'
  | { custom: string }

/** Trace 事件 */
export interface TraceEvent {
  eventId: string
  eventType: TraceEventType
  timestamp: number
  data: Record<string, unknown>
  durationMs?: number
}

// ============================================================================
// 风险等级
// ============================================================================

export type RiskLevel = 'low' | 'medium' | 'high' | 'critical'

/** 根据风险等级获取显示颜色 */
export function getRiskLevelColor(level: RiskLevel): string {
  switch (level) {
    case 'low': return '#22c55e'      // green
    case 'medium': return '#eab308'   // yellow
    case 'high': return '#f97316'     // orange
    case 'critical': return '#ef4444' // red
    default: return '#6b7280'         // gray
  }
}

/** 根据风险等级获取显示标签 */
export function getRiskLevelLabel(level: RiskLevel): string {
  switch (level) {
    case 'low': return '低风险'
    case 'medium': return '中风险'
    case 'high': return '高风险'
    case 'critical': return '极高风险'
    default: return '未知'
  }
}


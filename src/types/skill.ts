/**
 * Skill 系统类型定义
 */

// ============================================================================
// Skill 定义
// ============================================================================

/** 风险等级 */
export enum RiskLevel {
  R0 = 'R0', // 只读操作，无风险
  R1 = 'R1', // 创建/修改本地数据
  R2 = 'R2', // 需要确认的敏感操作
  R3 = 'R3', // 高风险操作
}

/** Skill 来源类型 */
export type SkillSource =
  | { type: 'Builtin' }
  | { type: 'MCP'; server_id: string; endpoint: string }
  | { type: 'Plugin'; plugin_id: string; plugin_path: string };

/** 能力特性 */
export interface SkillCapabilities {
  streaming: boolean;
  pagination: boolean;
  dry_run: boolean;
  cancellable: boolean;
}

/** 示例 */
export interface SkillExample {
  input_text: string;
  arguments: Record<string, unknown>;
  result_summary: string;
}

/** Skill 完整定义 */
export interface Skill {
  id: string;
  version: string;
  schema_hash: string;
  name: string;
  description_short: string;
  description_long: string;
  args_schema: Record<string, unknown>;
  result_schema: Record<string, unknown>;
  tags: string[];
  aliases: string[];
  examples: SkillExample[];
  risk_level: RiskLevel;
  idempotent: boolean;
  capabilities: SkillCapabilities;
  source: SkillSource;
  enabled: boolean;
  deprecated: boolean;
  replaced_by: string | null;
  timeout_ms: number;
  max_retries: number;
}

/** Skill 简要信息 */
export interface SkillBrief {
  id: string;
  name: string;
  description_short: string;
  tags: string[];
  risk_level: RiskLevel;
}

// ============================================================================
// 执行契约
// ============================================================================

/** 调用者上下文 */
export interface CallerContext {
  user_id?: string;
  session_id?: string;
  original_input: string;
  security_level: number;
}

/** Skill 调用请求 */
export interface SkillCall {
  call_id: string;
  trace_id: string;
  skill_id: string;
  skill_version?: string;
  arguments: Record<string, unknown>;
  idempotency_key?: string;
  dry_run: boolean;
  caller_context: CallerContext;
  created_at: number;
}

/** 执行状态 */
export type ExecutionStatus =
  | { type: 'success' }
  | { type: 'partial_success' }
  | { type: 'failed' }
  | { type: 'requires_confirmation'; prompt: string }
  | { type: 'cancelled' }
  | { type: 'timeout' };

/** Skill 错误 */
export interface SkillError {
  code: string;
  message: string;
  details?: Record<string, unknown>;
  retryable: boolean;
}

/** 副作用类型 */
export type EffectType = 'created' | 'updated' | 'deleted';

/** 副作用 */
export interface SideEffect {
  effect_type: EffectType;
  resource_type: string;
  resource_id: string;
  summary: string;
  timestamp: number;
}

/** 审计事件类型 */
export type AuditEventType =
  | 'skill_called'
  | 'arguments_validated'
  | 'confirmation_requested'
  | 'confirmation_received'
  | 'execution_started'
  | 'execution_completed'
  | 'execution_failed';

/** 审计事件 */
export interface AuditEvent {
  event_id: string;
  event_type: AuditEventType;
  timestamp: number;
  details: Record<string, unknown>;
}

/** Skill 执行结果 */
export interface SkillResult {
  call_id: string;
  trace_id: string;
  status: ExecutionStatus;
  data?: Record<string, unknown>;
  error?: SkillError;
  partial: boolean;
  side_effects: SideEffect[];
  audit_events: AuditEvent[];
  duration_ms: number;
  completed_at: number;
}

// ============================================================================
// 意图识别
// ============================================================================

/** 候选 Skill */
export interface SkillCandidate {
  skill_id: string;
  confidence: number;
  reasoning: string;
}

/** 意图识别结果 */
export interface SkillMatch {
  trace_id: string;
  skill_id: string;
  arguments: Record<string, unknown>;
  confidence: number;
  reasoning: string;
  candidates: SkillCandidate[];
  requires_confirmation: boolean;
  confirmation_prompt?: string;
  validation_passed: boolean;
  validation_errors: string[];
  repair_attempts: number;
}

// ============================================================================
// API 请求/响应
// ============================================================================

/** 识别请求 */
export interface RecognizeRequest {
  input: string;
  security_level?: number;
}

/** 识别响应 */
export interface RecognizeResponse {
  match_result: SkillMatch;
  trace_id: string;
}

/** 执行请求 */
export interface ExecuteRequest {
  skill_id: string;
  arguments: Record<string, unknown>;
  trace_id?: string;
  security_level?: number;
  dry_run?: boolean;
  idempotency_key?: string;
}

/** Skills 列表响应 */
export interface ListSkillsResponse {
  skills: SkillBrief[];
  total: number;
}

/** Skill 详情响应 */
export interface SkillDetailResponse {
  skill?: Skill;
  found: boolean;
}

/** Skill 统计响应 */
export interface SkillStatsResponse {
  total_skills: number;
  builtin_count: number;
  mcp_count: number;
  plugin_count: number;
  enabled_count: number;
  by_risk_level: Record<string, number>;
}

// ============================================================================
// 会话和多轮对话
// ============================================================================

/** 列表项 */
export interface ListItem {
  index: number;
  id: string;
  title: string;
  item_type: string;
  metadata?: Record<string, unknown>;
}

/** 列表元数据 */
export interface ListMeta {
  has_more: boolean;
  current_page: number;
  total_pages: number;
  total: number;
  selectable: boolean;
  list_type: string;
}

/** AI 对话 V2 请求 */
export interface AIChatV2Request {
  input: string;
  useLlm?: boolean;
  sessionId?: string;
}

/** AI 对话 V2 响应 */
export interface AIChatV2Response {
  success: boolean;
  message: string;
  data?: Record<string, unknown>;
  suggestions: string[];
  decision: Record<string, unknown>;
  processing_time_ms: number;
  sessionId: string;
  listMeta?: ListMeta;
  formAction?: FormAction;
}

// ============================================================================
// 动态表单
// ============================================================================

/** 表单字段类型 */
export type FieldType = 'text' | 'textarea' | 'number' | 'date' | 'datetime' | 'select' | 'checkbox' | 'radio';

/** 选择选项 */
export interface SelectOption {
  value: string;
  label: string;
}

/** 表单字段 */
export interface FormField {
  name: string;
  label: string;
  field_type: FieldType;
  required: boolean;
  placeholder?: string;
  default_value?: string;
  options?: SelectOption[];
  min?: number;
  max?: number;
  pattern?: string;
  help_text?: string;
}

/** 表单 Schema */
export interface FormSchema {
  title: string;
  description?: string;
  fields: FormField[];
  submit_skill_id: string;
  submit_label: string;
  cancel_label?: string;
}

/** 表单动作（触发显示表单） */
export interface FormAction {
  trigger: string;
  form_schema: FormSchema;
}

// ============================================================================
// 辅助函数
// ============================================================================

/** 获取风险等级显示颜色 */
export function getRiskLevelColor(level: RiskLevel): string {
  switch (level) {
    case RiskLevel.R0:
      return 'text-green-500';
    case RiskLevel.R1:
      return 'text-blue-500';
    case RiskLevel.R2:
      return 'text-yellow-500';
    case RiskLevel.R3:
      return 'text-red-500';
    default:
      return 'text-gray-500';
  }
}

/** 获取风险等级显示文本 */
export function getRiskLevelText(level: RiskLevel): string {
  switch (level) {
    case RiskLevel.R0:
      return '只读';
    case RiskLevel.R1:
      return '本地写入';
    case RiskLevel.R2:
      return '需确认';
    case RiskLevel.R3:
      return '高风险';
    default:
      return '未知';
  }
}

/** 获取来源类型显示文本 */
export function getSourceTypeText(source: SkillSource): string {
  switch (source.type) {
    case 'Builtin':
      return '内置';
    case 'MCP':
      return 'MCP';
    case 'Plugin':
      return '插件';
    default:
      return '未知';
  }
}

/** 检查执行状态是否成功 */
export function isStatusSuccess(status: ExecutionStatus): boolean {
  return status.type === 'success' || status.type === 'partial_success';
}

/** 检查执行状态是否需要确认 */
export function isStatusRequiresConfirmation(status: ExecutionStatus): boolean {
  return status.type === 'requires_confirmation';
}


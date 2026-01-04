/**
 * 安全相关类型定义
 * 四级安全模型：L0-L3
 */

/** 安全等级 */
export type SecurityLevel = 0 | 1 | 2 | 3

/** 安全等级名称映射 */
export const SecurityLevelNames: Record<SecurityLevel, string> = {
  0: 'Public',      // L0: 公开 - 可同步，可送 LLM
  1: 'Personal',    // L1: 个人 - 可同步，可送 LLM（裁剪）
  2: 'Secret',      // L2: 秘密 - 可同步（密文），默认不送 LLM
  3: 'Air-gapped',  // L3: 隔离 - 永不离开本机
}

/** 安全等级描述 */
export const SecurityLevelDescriptions: Record<SecurityLevel, string> = {
  0: '可同步到云端，可发送给云端 AI',
  1: '可同步到云端，发送 AI 时会裁剪敏感信息',
  2: '以加密形式同步，默认不发送给云端 AI',
  3: '永不离开本机，永不发送给任何外部服务',
}

/** 安全等级颜色 */
export const SecurityLevelColors: Record<SecurityLevel, string> = {
  0: 'security-public',
  1: 'security-personal',
  2: 'security-secret',
  3: 'security-airgapped',
}

/** 策略动作类型 */
export type PolicyAction = 
  | 'view'           // 查看
  | 'send_to_llm'    // 发送到 LLM
  | 'sync'           // 同步
  | 'export'         // 导出
  | 'share'          // 分享
  | 'tool_call'      // Agent 工具调用

/** 策略决策结果 */
export type PolicyDecision = 
  | 'allow'          // 允许
  | 'deny'           // 拒绝
  | 'confirm'        // 需要确认
  | 'grant'          // 需要授权

/** 策略检查请求 */
export interface PolicyCheckRequest {
  action: PolicyAction
  securityLevel: SecurityLevel
  targetId?: string
  toolRisk?: ToolRiskLevel
}

/** 策略检查响应 */
export interface PolicyCheckResponse {
  decision: PolicyDecision
  reason?: string
  requiresConfirmation?: boolean
  confirmationMessage?: string
}

/** 工具风险等级 */
export type ToolRiskLevel = 
  | 'R0'  // 只读，无副作用
  | 'R1'  // 本地写入，可撤销
  | 'R2'  // 外部通信，不可撤销
  | 'R3'  // 高风险操作（删除、发送等）

/** 审计日志条目 */
export interface AuditLogEntry {
  id: string
  action: PolicyAction
  targetId?: string
  targetType?: string
  securityLevel: SecurityLevel
  decision: PolicyDecision
  reasonCode?: string
  contextHash?: string
  createdAt: number
}


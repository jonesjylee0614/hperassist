/**
 * Security Store - 管理安全和策略状态
 * 支持 Tauri 和 Web 双模式
 */

import { defineStore } from 'pinia'
import { ref, computed } from 'vue'
import { invoke } from '@/api/bridge'
import type { 
  SecurityLevel, 
  PolicyAction, 
  PolicyCheckRequest, 
  PolicyCheckResponse,
  AuditLogEntry 
} from '@/types'

export const useSecurityStore = defineStore('security', () => {
  // State
  const defaultSecurityLevel = ref<SecurityLevel>(1)  // 默认 L1 Personal
  const auditLogs = ref<AuditLogEntry[]>([])
  const loading = ref(false)
  const error = ref<string | null>(null)
  const isUnlocked = ref(false)  // 数据库是否已解锁
  const lastUnlockTime = ref<number | null>(null)

  // Getters
  const isLocked = computed(() => !isUnlocked.value)

  const recentAuditLogs = computed(() => 
    [...auditLogs.value]
      .sort((a, b) => b.createdAt - a.createdAt)
      .slice(0, 100)
  )

  const auditLogsByAction = computed(() => {
    const grouped: Record<PolicyAction, AuditLogEntry[]> = {
      view: [],
      send_to_llm: [],
      sync: [],
      export: [],
      share: [],
      tool_call: [],
    }
    auditLogs.value.forEach(log => {
      if (grouped[log.action]) {
        grouped[log.action].push(log)
      }
    })
    return grouped
  })

  // Actions
  async function unlock(password: string) {
    loading.value = true
    error.value = null

    try {
      await invoke('unlock_database', { password })
      isUnlocked.value = true
      lastUnlockTime.value = Date.now()
      return true
    } catch (e) {
      error.value = e instanceof Error ? e.message : '解锁失败'
      console.error('Failed to unlock database:', e)
      return false
    } finally {
      loading.value = false
    }
  }

  async function lock() {
    try {
      await invoke('lock_database')
      isUnlocked.value = false
      lastUnlockTime.value = null
      return true
    } catch (e) {
      console.error('Failed to lock database:', e)
      return false
    }
  }

  async function checkPolicy(request: PolicyCheckRequest): Promise<PolicyCheckResponse> {
    try {
      const response = await invoke<PolicyCheckResponse>('check_policy', { request })
      return response
    } catch (e) {
      console.error('Failed to check policy:', e)
      return {
        decision: 'deny',
        reason: '策略检查失败',
      }
    }
  }

  async function fetchAuditLogs(limit: number = 100) {
    loading.value = true
    error.value = null

    try {
      const logs = await invoke<AuditLogEntry[]>('get_audit_logs', { limit })
      auditLogs.value = logs
    } catch (e) {
      error.value = e instanceof Error ? e.message : '获取审计日志失败'
      console.error('Failed to fetch audit logs:', e)
    } finally {
      loading.value = false
    }
  }

  async function logAction(
    action: PolicyAction,
    targetId: string | undefined,
    targetType: string | undefined,
    securityLevel: SecurityLevel,
    decision: 'allow' | 'deny' | 'confirm' | 'grant',
    reasonCode?: string
  ) {
    try {
      await invoke('log_audit', {
        action,
        targetId,
        targetType,
        securityLevel,
        decision,
        reasonCode,
      })
    } catch (e) {
      console.error('Failed to log action:', e)
    }
  }

  function setDefaultSecurityLevel(level: SecurityLevel) {
    defaultSecurityLevel.value = level
    localStorage.setItem('defaultSecurityLevel', level.toString())
  }

  function loadDefaultSecurityLevel() {
    const stored = localStorage.getItem('defaultSecurityLevel')
    if (stored) {
      const level = parseInt(stored) as SecurityLevel
      if ([0, 1, 2, 3].includes(level)) {
        defaultSecurityLevel.value = level
      }
    }
  }

  // 初始化
  loadDefaultSecurityLevel()

  return {
    // State
    defaultSecurityLevel,
    auditLogs,
    loading,
    error,
    isUnlocked,
    lastUnlockTime,
    // Getters
    isLocked,
    recentAuditLogs,
    auditLogsByAction,
    // Actions
    unlock,
    lock,
    checkPolicy,
    fetchAuditLogs,
    logAction,
    setDefaultSecurityLevel,
    loadDefaultSecurityLevel,
  }
})


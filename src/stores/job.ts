/**
 * Job Store - 异步任务管理
 * 
 * 所有慢操作通过 Job 系统执行，UI 永不阻塞。
 */

import { defineStore } from 'pinia'
import { ref, computed } from 'vue'
import { invoke } from '@/api/bridge'
import type { 
  Job, 
  JobStatus, 
  JobType, 
  JobPriority, 
  JobProgress,
  JobStats,
  SubmitJobResponse 
} from '@/types/job'

export const useJobStore = defineStore('job', () => {
  // ============ 状态 ============
  
  /** 所有 Jobs (按 id 索引) */
  const jobs = ref<Map<string, Job>>(new Map())
  
  /** 加载状态 */
  const isLoading = ref(false)
  
  /** 错误信息 */
  const error = ref<string | null>(null)
  
  /** Job 统计 */
  const stats = ref<JobStats>({
    queued: 0,
    running: 0,
    done: 0,
    failed: 0,
    cancelled: 0
  })

  // ============ 计算属性 ============

  /** 所有 Jobs 列表 */
  const jobList = computed(() => Array.from(jobs.value.values()))

  /** 排队中的 Jobs */
  const queuedJobs = computed(() => 
    jobList.value.filter(j => j.status === 'queued')
  )

  /** 运行中的 Jobs */
  const runningJobs = computed(() => 
    jobList.value.filter(j => j.status === 'running')
  )

  /** 已完成的 Jobs */
  const completedJobs = computed(() => 
    jobList.value.filter(j => j.status === 'done')
  )

  /** 是否有运行中的任务 */
  const hasRunningJobs = computed(() => runningJobs.value.length > 0)

  // ============ 方法 ============

  /** 提交 Job */
  async function submitJob(
    jobType: JobType, 
    priority: JobPriority = 'Normal'  // 使用 PascalCase 与 Rust enum 保持一致
  ): Promise<string> {
    try {
      const response = await invoke<SubmitJobResponse>('submit_job', {
        request: {
          job_type: transformJobTypeToSnakeCase(jobType),
          priority
        }
      })
      
      // 创建本地 Job 记录 - 使用 snake_case 字段名与 Rust 保持一致
      const job: Job = {
        id: response.job_id,
        job_type: jobType,
        status: response.status,
        priority,
        progress: {},
        created_at: Date.now(),
        retry_count: 0,
        max_retries: 3
      }
      jobs.value.set(job.id, job)
      
      // 启动轮询
      pollJobStatus(job.id)
      
      return response.job_id
    } catch (e) {
      error.value = e instanceof Error ? e.message : String(e)
      throw e
    }
  }

  /** 转换 JobType 为 snake_case 格式 */
  function transformJobTypeToSnakeCase(jobType: JobType): Record<string, unknown> {
    const result: Record<string, unknown> = { type: jobType.type }
    
    // 复制其他属性
    for (const [key, value] of Object.entries(jobType)) {
      if (key === 'type') continue
      // camelCase to snake_case
      const snakeKey = key.replace(/([A-Z])/g, '_$1').toLowerCase()
      result[snakeKey] = value
    }
    
    return result
  }

  /** 获取 Job 状态 */
  async function getJob(jobId: string): Promise<Job | null> {
    try {
      const job = await invoke<Job | null>('get_job', { job_id: jobId })
      if (job) {
        jobs.value.set(job.id, job)
      }
      return job
    } catch (e) {
      error.value = e instanceof Error ? e.message : String(e)
      return null
    }
  }

  /** 获取所有 Jobs */
  async function fetchJobs(status?: JobStatus): Promise<void> {
    isLoading.value = true
    try {
      const jobList = await invoke<Job[]>('get_jobs', { status })
      jobs.value.clear()
      for (const job of jobList) {
        jobs.value.set(job.id, job)
      }
    } catch (e) {
      error.value = e instanceof Error ? e.message : String(e)
    } finally {
      isLoading.value = false
    }
  }

  /** 取消 Job */
  async function cancelJob(jobId: string): Promise<void> {
    try {
      await invoke('cancel_job', { job_id: jobId })
      const job = jobs.value.get(jobId)
      if (job) {
        job.status = 'cancelled'
        job.completed_at = Date.now()  // 使用 snake_case 与 Rust 保持一致
      }
    } catch (e) {
      error.value = e instanceof Error ? e.message : String(e)
      throw e
    }
  }

  /** 等待 Job 完成 */
  async function waitForJob(jobId: string, timeoutSecs = 120): Promise<Job> {
    try {
      const job = await invoke<Job>('wait_for_job', { 
        job_id: jobId, 
        timeout_secs: timeoutSecs 
      })
      jobs.value.set(job.id, job)
      return job
    } catch (e) {
      error.value = e instanceof Error ? e.message : String(e)
      throw e
    }
  }

  /** 获取统计信息 */
  async function fetchStats(): Promise<void> {
    try {
      stats.value = await invoke<JobStats>('get_job_stats', {})
    } catch (e) {
      // 忽略统计错误
    }
  }

  /** 轮询 Job 状态 */
  async function pollJobStatus(jobId: string, intervalMs = 500): Promise<void> {
    const poll = async () => {
      const job = await getJob(jobId)
      if (!job) return
      
      // 如果 Job 还在运行，继续轮询
      if (job.status === 'queued' || job.status === 'running') {
        setTimeout(poll, intervalMs)
      }
    }
    
    poll()
  }

  /** 更新 Job 进度 (用于本地更新) */
  function updateJobProgress(jobId: string, progress: JobProgress): void {
    const job = jobs.value.get(jobId)
    if (job) {
      job.progress = progress
    }
  }

  /** 清除已完成的 Jobs */
  function clearCompletedJobs(): void {
    for (const [id, job] of jobs.value.entries()) {
      if (job.status === 'done' || job.status === 'failed' || job.status === 'cancelled') {
        jobs.value.delete(id)
      }
    }
  }

  // ============ 便捷方法 ============

  /** 提交 LLM 对话 Job - 使用 snake_case 字段名 */
  async function submitLlmChat(options: {
    prompt: string
    context?: string[]
    max_tokens?: number
    temperature?: number
    provider?: string
    model?: string
  }): Promise<string> {
    return submitJob({
      type: 'llm_chat',
      ...options
    }, 'High')  // 使用 PascalCase 与 Rust enum 保持一致
  }

  /** 提交搜索 Job */
  async function submitSearch(query: string, filters?: Record<string, unknown>): Promise<string> {
    return submitJob({
      type: 'search',
      query,
      filters
    }, 'High')  // 使用 PascalCase 与 Rust enum 保持一致
  }

  /** 提交洞察计算 Job */
  async function submitComputeInsights(): Promise<string> {
    return submitJob({ type: 'compute_insights' }, 'Normal')  // 使用 PascalCase 与 Rust enum 保持一致
  }

  /** 执行 LLM 对话并等待结果 - 使用 snake_case 字段名 */
  async function executeLlmChat(options: {
    prompt: string
    context?: string[]
    max_tokens?: number
    temperature?: number
    provider?: string
    model?: string
  }): Promise<unknown> {
    const jobId = await submitLlmChat(options)
    const job = await waitForJob(jobId)
    
    if (job.status === 'failed') {
      throw new Error(job.error || 'LLM 调用失败')
    }
    
    return job.result
  }

  return {
    // 状态
    jobs,
    isLoading,
    error,
    stats,
    // 计算属性
    jobList,
    queuedJobs,
    runningJobs,
    completedJobs,
    hasRunningJobs,
    // 方法
    submitJob,
    getJob,
    fetchJobs,
    cancelJob,
    waitForJob,
    fetchStats,
    updateJobProgress,
    clearCompletedJobs,
    // 便捷方法
    submitLlmChat,
    submitSearch,
    submitComputeInsights,
    executeLlmChat
  }
})


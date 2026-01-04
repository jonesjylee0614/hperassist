/**
 * Job 系统类型定义
 * 
 * Job 系统用于异步执行所有慢操作（>50ms），
 * UI 提交 Job 后立即获得 job_id，通过事件/轮询获取进度。
 * 
 * 注意：字段命名使用 snake_case 与 Rust 后端保持一致
 */

/** Job 状态 - 使用 snake_case 与 Rust 保持一致 */
export type JobStatus = 'queued' | 'running' | 'done' | 'failed' | 'cancelled'

/** Job 优先级 - 使用 PascalCase 与 Rust enum 保持一致 */
export type JobPriority = 'Low' | 'Normal' | 'High' | 'Urgent'

/** Job 类型 - 使用 snake_case 与 Rust 保持一致 */
export type JobType =
  | { type: 'llm_chat'; prompt: string; context?: string[]; max_tokens?: number; temperature?: number; provider?: string; model?: string }
  | { type: 'llm_check_availability' }
  | { type: 'search'; query: string; filters?: Record<string, unknown> }
  | { type: 'ai_classify'; content: string }
  | { type: 'ai_summarize'; content: string }
  | { type: 'ai_extract_entities'; content: string }
  | { type: 'compute_insights' }
  | { type: 'sync_push'; entries: string[] }
  | { type: 'sync_pull'; since_seq: number }
  | { type: 'index_build'; entry_ids?: string[] }
  | { type: 'embedding_generate'; texts: string[] }

/** Job 进度 - 使用 snake_case 与 Rust 保持一致 */
export interface JobProgress {
  current_step?: string
  total_steps?: number
  current_step_index?: number
  percentage?: number
  partial_result?: unknown
}

/** Job 定义 - 使用 snake_case 与 Rust 保持一致 */
export interface Job {
  id: string
  job_type: JobType
  status: JobStatus
  priority: JobPriority
  progress: JobProgress
  result?: unknown
  error?: string
  created_at: number
  started_at?: number
  completed_at?: number
  retry_count: number
  max_retries: number
}

/** 提交 Job 请求 - 使用 snake_case 与 Rust 保持一致 */
export interface SubmitJobRequest {
  job_type: JobType
  priority?: JobPriority
}

/** 提交 Job 响应 - 使用 snake_case 与 Rust 保持一致 */
export interface SubmitJobResponse {
  job_id: string
  status: JobStatus
}

/** Job 统计 */
export interface JobStats {
  queued: number
  running: number
  done: number
  failed: number
  cancelled: number
}

/** Job 事件类型 */
export type JobEvent =
  | { event: 'created'; job: Job }
  | { event: 'started'; job_id: string }
  | { event: 'progress'; job_id: string; progress: JobProgress }
  | { event: 'completed'; job_id: string; result: unknown }
  | { event: 'failed'; job_id: string; error: string }
  | { event: 'cancelled'; job_id: string }


/**
 * API 通用类型定义
 */

/** 通用 API 响应 */
export interface ApiResponse<T = unknown> {
  success: boolean
  data?: T
  error?: ApiError
}

/** API 错误 */
export interface ApiError {
  code: string
  message: string
  details?: Record<string, unknown>
}

/** 分页参数 */
export interface PaginationParams {
  page: number
  pageSize: number
}

/** 分页响应 */
export interface PaginatedResponse<T> {
  items: T[]
  total: number
  page: number
  pageSize: number
  totalPages: number
  hasMore: boolean
}

/** 搜索结果项 */
export interface SearchResult {
  id: string
  type: 'entry' | 'task'
  title: string
  snippet: string
  score: number
  highlights: string[]
  createdAt: number
}

/** 搜索请求 */
export interface SearchRequest {
  query: string
  type?: 'fts' | 'semantic' | 'hybrid'
  filters?: SearchFilters
  page?: number
  pageSize?: number
}

/** 搜索过滤器 */
export interface SearchFilters {
  entryTypes?: string[]
  securityLevels?: number[]
  dateRange?: {
    start?: number
    end?: number
  }
}

/** 搜索响应 */
export interface SearchResponse {
  results: SearchResult[]
  total: number
  took: number  // 耗时(ms)
  query: string
}

/** LLM 请求 - 使用 camelCase (Rust 端有 serde rename) */
export interface LLMRequest {
  prompt: string
  context?: string[]
  maxTokens?: number
  temperature?: number
  provider?: 'local' | 'cloud' | 'bailian'
  model?: string
}

/** LLM 响应 - 使用 camelCase (Rust 端有 serde rename) */
export interface LLMResponse {
  content: string
  model: string
  provider: 'local' | 'cloud' | 'bailian'
  tokensUsed: {
    prompt: number
    completion: number
    total: number
  }
  finishReason: 'stop' | 'length' | 'error'
  // 兼容 snake_case (以防某些情况下没有 rename)
  tokens_used?: {
    prompt: number
    completion: number
    total: number
  }
}

/** 同步状态 */
export interface SyncStatus {
  lastSyncAt?: number
  pendingChanges: number
  syncInProgress: boolean
  error?: string
}

/** 设备信息 */
export interface DeviceInfo {
  id: string
  name: string
  platform: string
  lastActiveAt: number
  isCurrentDevice: boolean
}


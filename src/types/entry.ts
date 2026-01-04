/**
 * Entry 相关类型定义
 * Entry 是系统中的核心对象，代表用户的原始输入
 */

import type { SecurityLevel } from './security'

/** Entry 类型枚举 */
export type EntryType = 
  | 'idea'       // 想法/灵感
  | 'task'       // 任务
  | 'diary'      // 日记
  | 'knowledge'  // 知识点
  | 'emotion'    // 情绪记录
  | 'unknown'    // 未分类

/** Entry 状态 */
export type EntryStatus = 'active' | 'archived' | 'deleted'

/** Entry 基础接口 */
export interface Entry {
  id: string
  content: string              // 解密后的内容
  securityLevel: SecurityLevel
  entryType: EntryType
  status: EntryStatus
  createdAt: number            // Unix timestamp (ms)
  updatedAt: number
  deletedAt?: number
  version: number
}

/** 创建 Entry 的请求 */
export interface CreateEntryRequest {
  content: string
  securityLevel: SecurityLevel
  entryType?: EntryType        // 可选，AI 会自动识别
}

/** 更新 Entry 的请求 */
export interface UpdateEntryRequest {
  id: string
  content?: string
  securityLevel?: SecurityLevel
  entryType?: EntryType
  status?: EntryStatus
}

/** Entry 派生数据 */
export interface EntryDerived {
  id: string
  entryId: string
  deriveType: DeriveType
  content?: string             // 摘要、实体等
  embedding?: number[]         // 向量
  createdAt: number
}

/** 派生类型 */
export type DeriveType = 
  | 'summary'        // 摘要
  | 'entity'         // 实体
  | 'embedding'      // 向量
  | 'classification' // 分类结果

/** Entry 关联（弱关系） */
export interface EntryLink {
  id: string
  sourceId: string
  targetId: string
  linkType: LinkType
  strength: number             // 0-1 关联强度
  createdAt: number
}

export type LinkType = 'related' | 'derived' | 'parent' | 'reference'

/** Entry 列表查询参数 */
export interface EntryListQuery {
  page?: number
  pageSize?: number
  entryType?: EntryType
  securityLevel?: SecurityLevel
  status?: EntryStatus
  startDate?: number
  endDate?: number
  keyword?: string
}

/** Entry 列表响应 */
export interface EntryListResponse {
  entries: Entry[]
  total: number
  page: number
  pageSize: number
  hasMore: boolean
}


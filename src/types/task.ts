/**
 * Task 相关类型定义
 * Task 是从 Entry 派生的强一致状态对象
 */

import type { SecurityLevel } from './security'

/** 任务状态 */
export type TaskStatus = 
  | 'pending'      // 待处理
  | 'in_progress'  // 进行中
  | 'completed'    // 已完成
  | 'cancelled'    // 已取消

/** 任务优先级 */
export type TaskPriority = 0 | 1 | 2 | 3  // 0=无, 1=低, 2=中, 3=高

/** 任务接口 */
export interface Task {
  id: string
  entryId?: string           // 关联的 Entry ID
  title: string              // 解密后的标题
  description?: string       // 详细描述
  status: TaskStatus
  priority: TaskPriority
  dueDate?: number           // 截止日期 (Unix timestamp)
  completedAt?: number       // 完成时间
  securityLevel: SecurityLevel
  tags: string[]
  createdAt: number
  updatedAt: number
}

/** 创建任务请求 */
export interface CreateTaskRequest {
  title: string
  description?: string
  priority?: TaskPriority
  dueDate?: number
  securityLevel: SecurityLevel
  tags?: string[]
  entryId?: string
}

/** 更新任务请求 */
export interface UpdateTaskRequest {
  id: string
  title?: string
  description?: string
  status?: TaskStatus
  priority?: TaskPriority
  dueDate?: number
  tags?: string[]
}

/** 任务列表查询参数 */
export interface TaskListQuery {
  status?: TaskStatus
  priority?: TaskPriority
  dueAfter?: number
  dueBefore?: number
  securityLevel?: SecurityLevel
  tags?: string[]
}

/** 今日调度项 */
export interface TodayScheduleItem {
  task: Task
  suggestedTime?: string     // 建议执行时间
  energyRequired: 'low' | 'medium' | 'high'  // 所需精力
  reason: string             // 调度原因
}

/** 今日调度响应 */
export interface TodaySchedule {
  items: TodayScheduleItem[]
  completedToday: number
  totalToday: number
  insights: string[]         // 今日洞察
}


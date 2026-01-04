/**
 * Task Store - 管理任务状态
 * 支持 Tauri 和 Web 双模式
 */

import { defineStore } from 'pinia'
import { ref, computed } from 'vue'
import { invoke } from '@/api/bridge'
import type { 
  Task, 
  TaskStatus, 
  TaskListQuery,
  CreateTaskRequest,
  UpdateTaskRequest,
  TodaySchedule 
} from '@/types'

export const useTaskStore = defineStore('task', () => {
  // State
  const tasks = ref<Task[]>([])
  const currentTask = ref<Task | null>(null)
  const todaySchedule = ref<TodaySchedule | null>(null)
  const loading = ref(false)
  const error = ref<string | null>(null)

  // Getters
  const tasksByStatus = computed(() => {
    const grouped: Record<TaskStatus, Task[]> = {
      pending: [],
      in_progress: [],
      completed: [],
      cancelled: [],
    }
    tasks.value.forEach(task => {
      grouped[task.status].push(task)
    })
    return grouped
  })

  const pendingTasks = computed(() => 
    tasks.value.filter(t => t.status === 'pending')
  )

  const inProgressTasks = computed(() => 
    tasks.value.filter(t => t.status === 'in_progress')
  )

  const completedTasks = computed(() => 
    tasks.value.filter(t => t.status === 'completed')
  )

  const overdueTasks = computed(() => {
    const now = Date.now()
    return tasks.value.filter(t => 
      t.dueDate && t.dueDate < now && 
      t.status !== 'completed' && t.status !== 'cancelled'
    )
  })

  const todayTasks = computed(() => {
    const today = new Date()
    today.setHours(0, 0, 0, 0)
    const todayStart = today.getTime()
    const todayEnd = todayStart + 24 * 60 * 60 * 1000
    
    return tasks.value.filter(t => 
      t.dueDate && t.dueDate >= todayStart && t.dueDate < todayEnd
    )
  })

  // Actions
  async function fetchTasks(query: TaskListQuery = {}) {
    loading.value = true
    error.value = null
    
    try {
      const result = await invoke<Task[]>('get_tasks', { query })
      tasks.value = result
    } catch (e) {
      error.value = e instanceof Error ? e.message : '获取任务失败'
      console.error('Failed to fetch tasks:', e)
    } finally {
      loading.value = false
    }
  }

  async function fetchTask(id: string) {
    loading.value = true
    error.value = null
    
    try {
      const task = await invoke<Task>('get_task', { id })
      currentTask.value = task
      return task
    } catch (e) {
      error.value = e instanceof Error ? e.message : '获取任务失败'
      console.error('Failed to fetch task:', e)
      return null
    } finally {
      loading.value = false
    }
  }

  async function createTask(request: CreateTaskRequest) {
    loading.value = true
    error.value = null
    
    try {
      const task = await invoke<Task>('create_task', { request })
      tasks.value.unshift(task)
      return task
    } catch (e) {
      error.value = e instanceof Error ? e.message : '创建任务失败'
      console.error('Failed to create task:', e)
      return null
    } finally {
      loading.value = false
    }
  }

  async function updateTask(request: UpdateTaskRequest) {
    loading.value = true
    error.value = null
    
    try {
      const task = await invoke<Task>('update_task', { request })
      const index = tasks.value.findIndex(t => t.id === task.id)
      if (index !== -1) {
        tasks.value[index] = task
      }
      if (currentTask.value?.id === task.id) {
        currentTask.value = task
      }
      return task
    } catch (e) {
      error.value = e instanceof Error ? e.message : '更新任务失败'
      console.error('Failed to update task:', e)
      return null
    } finally {
      loading.value = false
    }
  }

  async function deleteTask(id: string) {
    loading.value = true
    error.value = null
    
    try {
      await invoke('delete_task', { id })
      tasks.value = tasks.value.filter(t => t.id !== id)
      if (currentTask.value?.id === id) {
        currentTask.value = null
      }
      return true
    } catch (e) {
      error.value = e instanceof Error ? e.message : '删除任务失败'
      console.error('Failed to delete task:', e)
      return false
    } finally {
      loading.value = false
    }
  }

  async function completeTask(id: string) {
    return updateTask({ id, status: 'completed' })
  }

  async function startTask(id: string) {
    return updateTask({ id, status: 'in_progress' })
  }

  async function fetchTodaySchedule() {
    loading.value = true
    error.value = null
    
    try {
      const schedule = await invoke<TodaySchedule>('get_today_schedule')
      todaySchedule.value = schedule
      return schedule
    } catch (e) {
      error.value = e instanceof Error ? e.message : '获取今日调度失败'
      console.error('Failed to fetch today schedule:', e)
      return null
    } finally {
      loading.value = false
    }
  }

  function reset() {
    tasks.value = []
    currentTask.value = null
    todaySchedule.value = null
    loading.value = false
    error.value = null
  }

  return {
    // State
    tasks,
    currentTask,
    todaySchedule,
    loading,
    error,
    // Getters
    tasksByStatus,
    pendingTasks,
    inProgressTasks,
    completedTasks,
    overdueTasks,
    todayTasks,
    // Actions
    fetchTasks,
    fetchTask,
    createTask,
    updateTask,
    deleteTask,
    completeTask,
    startTask,
    fetchTodaySchedule,
    reset,
  }
})


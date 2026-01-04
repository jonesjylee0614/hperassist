/**
 * Entry Store - 管理所有 Entry 状态
 * 支持 Tauri 和 Web 双模式
 */

import { defineStore } from 'pinia'
import { ref, computed } from 'vue'
import { invoke } from '@/api/bridge'
import type { 
  Entry, 
  EntryListQuery, 
  EntryListResponse,
  CreateEntryRequest,
  UpdateEntryRequest,
  EntryType 
} from '@/types'

export const useEntryStore = defineStore('entry', () => {
  // State
  const entries = ref<Entry[]>([])
  const currentEntry = ref<Entry | null>(null)
  const loading = ref(false)
  const error = ref<string | null>(null)
  const total = ref(0)
  const page = ref(1)
  const pageSize = ref(20)
  const hasMore = ref(true)

  // Getters
  const entriesByType = computed(() => {
    const grouped: Record<EntryType, Entry[]> = {
      idea: [],
      task: [],
      diary: [],
      knowledge: [],
      emotion: [],
      unknown: [],
    }
    entries.value.forEach(entry => {
      grouped[entry.entryType].push(entry)
    })
    return grouped
  })

  const recentEntries = computed(() => {
    return [...entries.value]
      .sort((a, b) => b.createdAt - a.createdAt)
      .slice(0, 10)
  })

  const todayEntries = computed(() => {
    const today = new Date()
    today.setHours(0, 0, 0, 0)
    const todayStart = today.getTime()
    return entries.value.filter(e => e.createdAt >= todayStart)
  })

  // Actions
  async function fetchEntries(query: EntryListQuery = {}) {
    loading.value = true
    error.value = null
    
    console.log('[EntryStore] fetchEntries called with query:', query)
    
    try {
      const response = await invoke<EntryListResponse>('get_entries', {
        query: {
          page: query.page || page.value,
          pageSize: query.pageSize || pageSize.value,
          ...query,
        },
      })
      
      console.log('[EntryStore] fetchEntries response:', response)
      
      if (query.page === 1 || !query.page) {
        entries.value = response.entries
      } else {
        entries.value = [...entries.value, ...response.entries]
      }
      
      total.value = response.total
      page.value = response.page
      hasMore.value = response.hasMore
      
      console.log('[EntryStore] Updated entries count:', entries.value.length)
    } catch (e) {
      error.value = e instanceof Error ? e.message : '获取 Entry 失败'
      console.error('[EntryStore] Failed to fetch entries:', e)
    } finally {
      loading.value = false
    }
  }

  async function fetchEntry(id: string) {
    loading.value = true
    error.value = null
    
    try {
      const entry = await invoke<Entry>('get_entry', { id })
      currentEntry.value = entry
      return entry
    } catch (e) {
      error.value = e instanceof Error ? e.message : '获取 Entry 失败'
      console.error('Failed to fetch entry:', e)
      return null
    } finally {
      loading.value = false
    }
  }

  async function createEntry(request: CreateEntryRequest) {
    loading.value = true
    error.value = null
    
    console.log('[EntryStore] createEntry called with request:', request)
    
    try {
      const entry = await invoke<Entry>('create_entry', { request })
      console.log('[EntryStore] createEntry result:', entry)
      
      if (entry) {
        entries.value.unshift(entry)
        total.value += 1
        console.log('[EntryStore] Entry added, new count:', entries.value.length)
      }
      return entry
    } catch (e) {
      error.value = e instanceof Error ? e.message : '创建 Entry 失败'
      console.error('[EntryStore] Failed to create entry:', e)
      return null
    } finally {
      loading.value = false
    }
  }

  async function updateEntry(request: UpdateEntryRequest) {
    loading.value = true
    error.value = null
    
    try {
      const entry = await invoke<Entry>('update_entry', { request })
      const index = entries.value.findIndex(e => e.id === entry.id)
      if (index !== -1) {
        entries.value[index] = entry
      }
      if (currentEntry.value?.id === entry.id) {
        currentEntry.value = entry
      }
      return entry
    } catch (e) {
      error.value = e instanceof Error ? e.message : '更新 Entry 失败'
      console.error('Failed to update entry:', e)
      return null
    } finally {
      loading.value = false
    }
  }

  async function deleteEntry(id: string) {
    console.log('[EntryStore] deleteEntry called with id:', id)
    console.log('[EntryStore] Before delete, entries count:', entries.value.length)
    
    loading.value = true
    error.value = null
    
    try {
      console.log('[EntryStore] Calling invoke delete_entry...')
      await invoke('delete_entry', { id })
      console.log('[EntryStore] invoke delete_entry completed')
      
      const beforeCount = entries.value.length
      entries.value = entries.value.filter(e => e.id !== id)
      const afterCount = entries.value.length
      
      console.log('[EntryStore] After filter, entries count:', afterCount, 'removed:', beforeCount - afterCount)
      
      total.value -= 1
      if (currentEntry.value?.id === id) {
        currentEntry.value = null
      }
      return true
    } catch (e) {
      error.value = e instanceof Error ? e.message : '删除 Entry 失败'
      console.error('[EntryStore] Failed to delete entry:', e)
      return false
    } finally {
      loading.value = false
      console.log('[EntryStore] deleteEntry finished, loading:', loading.value)
    }
  }

  async function loadMore() {
    if (!hasMore.value || loading.value) return
    await fetchEntries({ page: page.value + 1 })
  }

  function reset() {
    entries.value = []
    currentEntry.value = null
    loading.value = false
    error.value = null
    total.value = 0
    page.value = 1
    hasMore.value = true
  }

  return {
    // State
    entries,
    currentEntry,
    loading,
    error,
    total,
    page,
    pageSize,
    hasMore,
    // Getters
    entriesByType,
    recentEntries,
    todayEntries,
    // Actions
    fetchEntries,
    fetchEntry,
    createEntry,
    updateEntry,
    deleteEntry,
    loadMore,
    reset,
  }
})


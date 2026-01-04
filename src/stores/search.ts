/**
 * Search Store - 管理搜索状态
 * 支持 Tauri 和 Web 双模式
 */

import { defineStore } from 'pinia'
import { ref, computed } from 'vue'
import { invoke } from '@/api/bridge'
import type { SearchRequest, SearchResponse, SearchResult, SearchFilters } from '@/types'

export const useSearchStore = defineStore('search', () => {
  // State
  const query = ref('')
  const results = ref<SearchResult[]>([])
  const loading = ref(false)
  const error = ref<string | null>(null)
  const total = ref(0)
  const took = ref(0)
  const searchType = ref<'fts' | 'semantic' | 'hybrid'>('hybrid')
  const filters = ref<SearchFilters>({})
  const recentSearches = ref<string[]>([])
  const maxRecentSearches = 10

  // Getters
  const hasResults = computed(() => results.value.length > 0)
  
  const resultsByType = computed(() => {
    const grouped: Record<string, SearchResult[]> = {
      entry: [],
      task: [],
    }
    results.value.forEach(result => {
      if (grouped[result.type]) {
        grouped[result.type].push(result)
      }
    })
    return grouped
  })

  // Actions
  async function search(searchQuery?: string) {
    const q = searchQuery || query.value
    if (!q.trim()) {
      results.value = []
      return
    }

    loading.value = true
    error.value = null
    query.value = q

    try {
      const request: SearchRequest = {
        query: q,
        type: searchType.value,
        filters: filters.value,
        page: 1,
        pageSize: 50,
      }

      const response = await invoke<SearchResponse>('search', { request })
      results.value = response.results
      total.value = response.total
      took.value = response.took

      // 添加到最近搜索
      addToRecentSearches(q)
    } catch (e) {
      error.value = e instanceof Error ? e.message : '搜索失败'
      console.error('Failed to search:', e)
    } finally {
      loading.value = false
    }
  }

  async function searchSemantic(text: string) {
    searchType.value = 'semantic'
    await search(text)
  }

  async function searchFTS(text: string) {
    searchType.value = 'fts'
    await search(text)
  }

  async function searchHybrid(text: string) {
    searchType.value = 'hybrid'
    await search(text)
  }

  function setFilters(newFilters: SearchFilters) {
    filters.value = newFilters
  }

  function clearFilters() {
    filters.value = {}
  }

  function addToRecentSearches(searchQuery: string) {
    const trimmed = searchQuery.trim()
    if (!trimmed) return

    // 移除重复项
    recentSearches.value = recentSearches.value.filter(s => s !== trimmed)
    
    // 添加到开头
    recentSearches.value.unshift(trimmed)
    
    // 限制数量
    if (recentSearches.value.length > maxRecentSearches) {
      recentSearches.value = recentSearches.value.slice(0, maxRecentSearches)
    }

    // 持久化到本地存储
    localStorage.setItem('recentSearches', JSON.stringify(recentSearches.value))
  }

  function loadRecentSearches() {
    try {
      const stored = localStorage.getItem('recentSearches')
      if (stored) {
        recentSearches.value = JSON.parse(stored)
      }
    } catch (e) {
      console.error('Failed to load recent searches:', e)
    }
  }

  function clearRecentSearches() {
    recentSearches.value = []
    localStorage.removeItem('recentSearches')
  }

  function reset() {
    query.value = ''
    results.value = []
    loading.value = false
    error.value = null
    total.value = 0
    took.value = 0
    filters.value = {}
  }

  // 初始化时加载最近搜索
  loadRecentSearches()

  return {
    // State
    query,
    results,
    loading,
    error,
    total,
    took,
    searchType,
    filters,
    recentSearches,
    // Getters
    hasResults,
    resultsByType,
    // Actions
    search,
    searchSemantic,
    searchFTS,
    searchHybrid,
    setFilters,
    clearFilters,
    addToRecentSearches,
    loadRecentSearches,
    clearRecentSearches,
    reset,
  }
})


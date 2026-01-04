<script setup lang="ts">
import { ref, computed, watch } from 'vue'
import { useSearchStore } from '@/stores/search'
import { LoadingSpinner, EmptyState } from '@/components/common'
import { useDebounceFn } from '@vueuse/core'

const searchStore = useSearchStore()

const searchInput = ref('')
const results = computed(() => searchStore.results)
const loading = computed(() => searchStore.loading)
const took = computed(() => searchStore.took)
const total = computed(() => searchStore.total)
const recentSearches = computed(() => searchStore.recentSearches)
const searchType = computed(() => searchStore.searchType)

// 防抖搜索
const debouncedSearch = useDebounceFn(() => {
  if (searchInput.value.trim()) {
    searchStore.search(searchInput.value)
  }
}, 300)

watch(searchInput, () => {
  debouncedSearch()
})

function handleSearch() {
  if (searchInput.value.trim()) {
    searchStore.search(searchInput.value)
  }
}

function handleRecentSearch(query: string) {
  searchInput.value = query
  searchStore.search(query)
}

function setSearchType(type: 'fts' | 'semantic' | 'hybrid') {
  searchStore.searchType = type
  if (searchInput.value.trim()) {
    searchStore.search(searchInput.value)
  }
}

function highlightText(text: string, highlights: string[]) {
  if (!highlights.length) return text
  // 简单高亮实现
  let result = text
  highlights.forEach(h => {
    const regex = new RegExp(`(${h})`, 'gi')
    result = result.replace(regex, '<mark class="bg-brand-500/30 text-brand-200 rounded px-0.5">$1</mark>')
  })
  return result
}
</script>

<template>
  <div class="search-view h-full flex flex-col">
      <!-- 搜索栏 -->
      <header class="px-6 py-6 border-b border-dark-800">
        <div class="max-w-2xl mx-auto">
          <!-- 搜索输入框 -->
          <div class="relative">
            <svg 
              class="absolute left-4 top-1/2 -translate-y-1/2 w-5 h-5 text-dark-500"
              fill="none" 
              viewBox="0 0 24 24" 
              stroke="currentColor"
            >
              <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" 
                    d="M21 21l-6-6m2-5a7 7 0 11-14 0 7 7 0 0114 0z" />
            </svg>
            <input
              v-model="searchInput"
              type="text"
              class="input-base pl-12 pr-4"
              placeholder="搜索你的记录..."
              @keydown.enter="handleSearch"
            />
          </div>

          <!-- 搜索类型切换 -->
          <div class="flex items-center gap-2 mt-4">
            <span class="text-sm text-dark-500">搜索方式：</span>
            <button
              v-for="type in ['hybrid', 'fts', 'semantic'] as const"
              :key="type"
              class="px-3 py-1 text-sm rounded-lg transition-colors"
              :class="searchType === type 
                ? 'bg-brand-600 text-white' 
                : 'bg-dark-800 text-dark-400 hover:bg-dark-700'"
              @click="setSearchType(type)"
            >
              {{ type === 'hybrid' ? '混合' : type === 'fts' ? '全文' : '语义' }}
            </button>
          </div>
        </div>
      </header>

      <!-- 内容区域 -->
      <div class="flex-1 overflow-auto">
        <div class="max-w-2xl mx-auto p-6">
          <!-- 最近搜索 -->
          <div v-if="!searchInput && recentSearches.length > 0" class="mb-8">
            <h3 class="text-sm font-medium text-dark-400 mb-3">最近搜索</h3>
            <div class="flex flex-wrap gap-2">
              <button
                v-for="query in recentSearches"
                :key="query"
                class="px-3 py-1.5 bg-dark-800 text-dark-300 text-sm rounded-lg 
                       hover:bg-dark-700 transition-colors"
                @click="handleRecentSearch(query)"
              >
                {{ query }}
              </button>
            </div>
          </div>

          <!-- 加载中 -->
          <div v-if="loading" class="flex justify-center py-12">
            <LoadingSpinner text="搜索中..." />
          </div>

          <!-- 搜索结果 -->
          <div v-else-if="searchInput && results.length > 0">
            <div class="flex items-center justify-between mb-4">
              <p class="text-sm text-dark-500">
                找到 {{ total }} 条结果，耗时 {{ took }}ms
              </p>
            </div>

            <div class="space-y-4">
              <div
                v-for="result in results"
                :key="result.id"
                class="card-hover"
              >
                <div class="flex items-center gap-2 mb-2">
                  <span 
                    class="text-xs px-2 py-0.5 rounded"
                    :class="result.type === 'entry' ? 'bg-brand-500/20 text-brand-400' : 'bg-security-personal/20 text-security-personal'"
                  >
                    {{ result.type === 'entry' ? '记录' : '任务' }}
                  </span>
                  <span class="text-xs text-dark-500">
                    {{ new Date(result.createdAt).toLocaleDateString('zh-CN') }}
                  </span>
                  <span class="ml-auto text-xs text-dark-600">
                    相关度 {{ (result.score * 100).toFixed(0) }}%
                  </span>
                </div>
                <h4 class="text-dark-200 font-medium mb-1">{{ result.title }}</h4>
                <p 
                  class="text-sm text-dark-400 line-clamp-2"
                  v-html="highlightText(result.snippet, result.highlights)"
                />
              </div>
            </div>
          </div>

          <!-- 无结果 -->
          <EmptyState
            v-else-if="searchInput && !loading"
            icon="search"
            title="没有找到相关结果"
            description="试试其他关键词，或使用语义搜索"
          />

          <!-- 初始状态 -->
          <div v-else class="text-center py-12">
            <div class="w-16 h-16 mx-auto mb-4 rounded-full bg-dark-800 flex items-center justify-center">
              <svg class="w-8 h-8 text-dark-500" fill="none" viewBox="0 0 24 24" stroke="currentColor">
                <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" 
                      d="M21 21l-6-6m2-5a7 7 0 11-14 0 7 7 0 0114 0z" />
              </svg>
            </div>
            <h3 class="text-lg text-dark-300 mb-2">搜索你的记忆</h3>
            <p class="text-sm text-dark-500">
              支持全文搜索和语义搜索，找到你曾经记录的一切
            </p>
          </div>
        </div>
      </div>
  </div>
</template>


<script setup lang="ts">
import { onMounted, computed, ref } from 'vue'
import { useEntryStore } from '@/stores/entry'
import { useSettingsStore } from '@/stores/settings'
import { EntryCard, LoadingSpinner, EmptyState } from '@/components/common'
import type { Entry } from '@/types'

// 检测是否在 Tauri 环境
const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window

// Tauri 对话框 (动态导入)
let askDialog: ((message: string, options?: { title?: string; kind?: 'info' | 'warning' | 'error' }) => Promise<boolean>) | null = null
if (isTauri) {
  import('@tauri-apps/plugin-dialog').then(mod => {
    askDialog = mod.ask
  })
}

const entryStore = useEntryStore()
const settingsStore = useSettingsStore()

// 删除中的 entry ID（防止重复点击）
const deletingId = ref<string | null>(null)

const entries = computed(() => entryStore.entries)
const loading = computed(() => entryStore.loading)
const hasMore = computed(() => entryStore.hasMore)

onMounted(() => {
  entryStore.fetchEntries()
})

function handleEntryClick(entry: Entry) {
  console.log('Entry clicked:', entry.id)
}

function handleEntryEdit(entry: Entry) {
  console.log('Edit entry:', entry.id)
}

async function handleEntryDelete(entry: Entry) {
  // 防止重复点击
  if (deletingId.value === entry.id) {
    console.log('[InboxView] Already deleting this entry, ignoring click')
    return
  }
  
  console.log('[InboxView] handleEntryDelete called, entry id:', entry.id)
  console.log('[InboxView] Current entries count:', entries.value.length)
  
  // 显示确认对话框
  let shouldDelete = false
  if (isTauri && askDialog) {
    // Tauri 环境：使用原生对话框
    shouldDelete = await askDialog('确定要删除这条记录吗？', {
      title: '确认删除',
      kind: 'warning'
    })
  } else {
    // 浏览器环境：使用 confirm()
    shouldDelete = confirm('确定要删除这条记录吗？')
  }
  
  console.log('[InboxView] confirm result:', shouldDelete)
  console.log('[InboxView] Entries count after confirm:', entries.value.length)
  
  if (shouldDelete) {
    deletingId.value = entry.id
    console.log('[InboxView] Deleting entry:', entry.id)
    try {
      const success = await entryStore.deleteEntry(entry.id)
      console.log('[InboxView] Delete result:', success)
    } finally {
      deletingId.value = null
    }
  }
}

function handleLoadMore() {
  entryStore.loadMore()
}

function openLauncher() {
  settingsStore.showLauncher()
}
</script>

<template>
  <div class="inbox-view h-full flex flex-col">
    <!-- 页面标题 -->
    <header class="flex items-center justify-between px-6 py-4 border-b border-dark-800">
      <div>
        <h1 class="text-xl font-semibold text-dark-100">Inbox</h1>
        <p class="text-sm text-dark-500 mt-1">
          所有输入统一进入，不强制分类
        </p>
      </div>
      <button class="btn-primary" @click="openLauncher">
        <svg class="w-4 h-4 mr-2" fill="none" viewBox="0 0 24 24" stroke="currentColor">
          <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 4v16m8-8H4" />
        </svg>
        新记录
      </button>
    </header>

    <!-- 内容区域 -->
    <div class="flex-1 overflow-auto">
      <!-- 加载中 -->
      <div v-if="loading && entries.length === 0" class="h-full flex items-center justify-center">
        <LoadingSpinner text="加载中..." />
      </div>

      <!-- 空状态 -->
      <EmptyState
        v-else-if="entries.length === 0"
        title="还没有任何记录"
        description="按 Win+Space 快速记录你的第一个想法"
        action-text="开始记录"
        @action="openLauncher"
      />

      <!-- Entry 列表 -->
      <div v-else class="p-6 space-y-4">
        <EntryCard
          v-for="entry in entries"
          :key="entry.id"
          :entry="entry"
          @click="handleEntryClick"
          @edit="handleEntryEdit"
          @delete="handleEntryDelete"
        />

        <!-- 加载更多 -->
        <div v-if="hasMore" class="py-4 text-center">
          <button
            class="btn-ghost"
            :disabled="loading"
            @click="handleLoadMore"
          >
            <span v-if="loading" class="flex items-center gap-2">
              <LoadingSpinner size="sm" />
              加载中...
            </span>
            <span v-else>加载更多</span>
          </button>
        </div>

        <!-- 没有更多了 -->
        <div v-else class="py-4 text-center text-sm text-dark-500">
          已经到底了
        </div>
      </div>
    </div>
  </div>
</template>


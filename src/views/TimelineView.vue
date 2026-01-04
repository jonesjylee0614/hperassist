<script setup lang="ts">
import { onMounted, computed } from 'vue'
import { useEntryStore } from '@/stores/entry'
import { LoadingSpinner, EmptyState } from '@/components/common'
import type { Entry } from '@/types'

const entryStore = useEntryStore()

const entries = computed(() => entryStore.entries)
const loading = computed(() => entryStore.loading)

onMounted(() => {
  entryStore.fetchEntries()
})

// 按日期分组
const entriesByDate = computed(() => {
  const groups: Record<string, Entry[]> = {}
  
  entries.value.forEach(entry => {
    const date = new Date(entry.createdAt).toLocaleDateString('zh-CN')
    if (!groups[date]) {
      groups[date] = []
    }
    groups[date].push(entry)
  })
  
  // 按日期倒序排列
  return Object.entries(groups)
    .sort(([a], [b]) => new Date(b).getTime() - new Date(a).getTime())
})

function formatDate(dateStr: string) {
  const date = new Date(dateStr)
  const today = new Date()
  const yesterday = new Date(today)
  yesterday.setDate(yesterday.getDate() - 1)
  
  if (date.toDateString() === today.toDateString()) {
    return '今天'
  }
  if (date.toDateString() === yesterday.toDateString()) {
    return '昨天'
  }
  
  return date.toLocaleDateString('zh-CN', {
    month: 'long',
    day: 'numeric',
    weekday: 'short',
  })
}

function formatTime(timestamp: number) {
  return new Date(timestamp).toLocaleTimeString('zh-CN', {
    hour: '2-digit',
    minute: '2-digit',
  })
}

function getEntryTypeIcon(type: string) {
  const icons: Record<string, string> = {
    idea: '💡',
    task: '✅',
    diary: '📔',
    knowledge: '📚',
    emotion: '💭',
    unknown: '📝',
  }
  return icons[type] || icons.unknown
}
</script>

<template>
  <div class="timeline-view h-full flex flex-col">
      <!-- 页面标题 -->
      <header class="px-6 py-4 border-b border-dark-800">
        <h1 class="text-xl font-semibold text-dark-100">时间轴</h1>
        <p class="text-sm text-dark-500 mt-1">
          按时间顺序回顾你的所有记录
        </p>
      </header>

      <!-- 内容区域 -->
      <div class="flex-1 overflow-auto">
        <!-- 加载中 -->
        <div v-if="loading && entries.length === 0" class="flex justify-center py-12">
          <LoadingSpinner text="加载中..." />
        </div>

        <!-- 空状态 -->
        <EmptyState
          v-else-if="entries.length === 0"
          title="时间轴是空的"
          description="开始记录，这里会显示你的所有记忆"
        />

        <!-- 时间轴 -->
        <div v-else class="p-6">
          <div 
            v-for="[date, dateEntries] in entriesByDate" 
            :key="date"
            class="relative pl-8 pb-8 last:pb-0"
          >
            <!-- 时间轴线 -->
            <div class="absolute left-3 top-2 bottom-0 w-px bg-dark-700" />
            
            <!-- 日期节点 -->
            <div class="absolute left-0 top-1 w-6 h-6 rounded-full bg-brand-600 
                        flex items-center justify-center z-10">
              <div class="w-2 h-2 rounded-full bg-white" />
            </div>

            <!-- 日期标题 -->
            <h3 class="text-lg font-semibold text-dark-200 mb-4">
              {{ formatDate(date) }}
              <span class="text-sm font-normal text-dark-500 ml-2">
                {{ dateEntries.length }} 条记录
              </span>
            </h3>

            <!-- 该日期的条目 -->
            <div class="space-y-3">
              <div
                v-for="entry in dateEntries"
                :key="entry.id"
                class="relative pl-6"
              >
                <!-- 小圆点 -->
                <div class="absolute -left-5 top-2 w-2 h-2 rounded-full bg-dark-600" />
                
                <!-- 条目卡片 -->
                <div class="card-hover p-4">
                  <div class="flex items-center gap-2 mb-2">
                    <span class="text-lg">{{ getEntryTypeIcon(entry.entryType) }}</span>
                    <span class="text-xs text-dark-500">
                      {{ formatTime(entry.createdAt) }}
                    </span>
                    <span 
                      class="security-badge ml-auto"
                      :class="{
                        'security-badge-public': entry.securityLevel === 0,
                        'security-badge-personal': entry.securityLevel === 1,
                        'security-badge-secret': entry.securityLevel === 2,
                        'security-badge-airgapped': entry.securityLevel === 3,
                      }"
                    >
                      L{{ entry.securityLevel }}
                    </span>
                  </div>
                  <p class="text-dark-200">{{ entry.content }}</p>
                </div>
              </div>
            </div>
          </div>
        </div>
      </div>
  </div>
</template>


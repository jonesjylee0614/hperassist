<script setup lang="ts">
import { computed } from 'vue'
import type { Entry } from '@/types'
import { SecurityLevelNames } from '@/types'

const props = defineProps<{
  entry: Entry
  compact?: boolean
}>()

const emit = defineEmits<{
  click: [entry: Entry]
  edit: [entry: Entry]
  delete: [entry: Entry]
}>()

const formattedDate = computed(() => {
  const date = new Date(props.entry.createdAt)
  const now = new Date()
  const diff = now.getTime() - date.getTime()
  
  // 小于 1 分钟
  if (diff < 60 * 1000) {
    return '刚刚'
  }
  
  // 小于 1 小时
  if (diff < 60 * 60 * 1000) {
    const minutes = Math.floor(diff / (60 * 1000))
    return `${minutes} 分钟前`
  }
  
  // 小于 24 小时
  if (diff < 24 * 60 * 60 * 1000) {
    const hours = Math.floor(diff / (60 * 60 * 1000))
    return `${hours} 小时前`
  }
  
  // 大于 24 小时
  return date.toLocaleDateString('zh-CN', {
    month: 'short',
    day: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
  })
})

const entryTypeLabel = computed(() => {
  const labels: Record<string, string> = {
    idea: '想法',
    task: '任务',
    diary: '日记',
    knowledge: '知识',
    emotion: '情绪',
    unknown: '未分类',
  }
  return labels[props.entry.entryType] || '未分类'
})

const securityBadgeClass = computed(() => {
  const classes: Record<number, string> = {
    0: 'security-badge-public',
    1: 'security-badge-personal',
    2: 'security-badge-secret',
    3: 'security-badge-airgapped',
  }
  return classes[props.entry.securityLevel] || 'security-badge-personal'
})

const entryTypeClass = computed(() => {
  const classes: Record<string, string> = {
    idea: 'entry-type-idea',
    task: 'entry-type-task',
    diary: 'entry-type-diary',
    knowledge: 'entry-type-knowledge',
    emotion: 'entry-type-emotion',
    unknown: 'bg-dark-600 text-dark-300',
  }
  return classes[props.entry.entryType] || classes.unknown
})
</script>

<template>
  <div 
    class="entry-card card-hover group"
    :class="{ 'p-3': compact, 'p-4': !compact }"
    @click="emit('click', entry)"
  >
    <!-- 头部信息 -->
    <div class="flex items-center gap-2 mb-2">
      <!-- 类型标签 -->
      <span class="entry-type" :class="entryTypeClass">
        {{ entryTypeLabel }}
      </span>
      
      <!-- 安全等级 -->
      <span class="security-badge" :class="securityBadgeClass">
        {{ SecurityLevelNames[entry.securityLevel] }}
      </span>
      
      <!-- 时间 -->
      <span class="ml-auto text-xs text-dark-500">
        {{ formattedDate }}
      </span>
    </div>

    <!-- 内容 -->
    <p 
      class="text-dark-200"
      :class="compact ? 'line-clamp-2 text-sm' : 'line-clamp-3'"
    >
      {{ entry.content }}
    </p>

    <!-- 操作按钮（悬停显示）-->
    <div 
      class="flex items-center gap-2 mt-3 opacity-0 group-hover:opacity-100 transition-opacity"
    >
      <button 
        class="btn-ghost px-2 py-1 text-xs"
        @click.stop="emit('edit', entry)"
      >
        编辑
      </button>
      <button 
        class="btn-ghost px-2 py-1 text-xs text-red-400 hover:text-red-300"
        @click.stop="() => { console.log('[EntryCard] Delete button clicked:', entry.id); emit('delete', entry) }"
      >
        删除
      </button>
    </div>
  </div>
</template>


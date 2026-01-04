<script setup lang="ts">
defineProps<{
  icon?: string
  title: string
  description?: string
  actionText?: string
}>()

const emit = defineEmits<{
  action: []
}>()
</script>

<template>
  <div class="empty-state flex flex-col items-center justify-center py-12 text-center">
    <!-- 图标 -->
    <div class="w-16 h-16 mb-4 rounded-full bg-dark-800 flex items-center justify-center">
      <svg 
        v-if="!icon || icon === 'inbox'"
        class="w-8 h-8 text-dark-500" 
        fill="none" 
        viewBox="0 0 24 24" 
        stroke="currentColor"
      >
        <path 
          stroke-linecap="round" 
          stroke-linejoin="round" 
          stroke-width="2" 
          d="M20 13V6a2 2 0 00-2-2H6a2 2 0 00-2 2v7m16 0v5a2 2 0 01-2 2H6a2 2 0 01-2-2v-5m16 0h-2.586a1 1 0 00-.707.293l-2.414 2.414a1 1 0 01-.707.293h-3.172a1 1 0 01-.707-.293l-2.414-2.414A1 1 0 006.586 13H4" 
        />
      </svg>
      <svg 
        v-else-if="icon === 'search'"
        class="w-8 h-8 text-dark-500" 
        fill="none" 
        viewBox="0 0 24 24" 
        stroke="currentColor"
      >
        <path 
          stroke-linecap="round" 
          stroke-linejoin="round" 
          stroke-width="2" 
          d="M21 21l-6-6m2-5a7 7 0 11-14 0 7 7 0 0114 0z" 
        />
      </svg>
      <svg 
        v-else-if="icon === 'task'"
        class="w-8 h-8 text-dark-500" 
        fill="none" 
        viewBox="0 0 24 24" 
        stroke="currentColor"
      >
        <path 
          stroke-linecap="round" 
          stroke-linejoin="round" 
          stroke-width="2" 
          d="M9 5H7a2 2 0 00-2 2v12a2 2 0 002 2h10a2 2 0 002-2V7a2 2 0 00-2-2h-2M9 5a2 2 0 002 2h2a2 2 0 002-2M9 5a2 2 0 012-2h2a2 2 0 012 2m-6 9l2 2 4-4" 
        />
      </svg>
    </div>

    <!-- 标题 -->
    <h3 class="text-lg font-medium text-dark-200 mb-2">{{ title }}</h3>
    
    <!-- 描述 -->
    <p v-if="description" class="text-sm text-dark-500 max-w-sm mb-4">
      {{ description }}
    </p>

    <!-- 操作按钮 -->
    <button 
      v-if="actionText" 
      class="btn-primary"
      @click="emit('action')"
    >
      {{ actionText }}
    </button>
  </div>
</template>


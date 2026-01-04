<script setup lang="ts">
import { useTauri } from '@/composables/useTauri'

defineProps<{
  title: string
}>()

const { minimize, toggleMaximize, close } = useTauri()
</script>

<template>
  <header 
    class="titlebar h-10 flex items-center bg-dark-900 border-b border-dark-800 select-none"
    data-tauri-drag-region
  >
    <!-- 左侧 Logo -->
    <div class="flex items-center gap-2 px-4" data-tauri-drag-region>
      <img src="/favicon.svg" class="w-5 h-5" alt="HyperAssist" />
      <span class="text-sm font-medium text-dark-300">{{ title }}</span>
    </div>

    <!-- 中间空白区域（可拖拽）-->
    <div class="flex-1" data-tauri-drag-region />

    <!-- 右侧窗口控制按钮 -->
    <div class="flex items-center h-full">
      <!-- 最小化 -->
      <button
        class="window-btn h-full px-4 hover:bg-dark-800 transition-colors"
        title="最小化"
        @click="minimize"
      >
        <svg class="w-4 h-4 text-dark-400" fill="none" viewBox="0 0 24 24" stroke="currentColor">
          <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M20 12H4" />
        </svg>
      </button>

      <!-- 最大化/还原 -->
      <button
        class="window-btn h-full px-4 hover:bg-dark-800 transition-colors"
        title="最大化"
        @click="toggleMaximize"
      >
        <svg class="w-4 h-4 text-dark-400" fill="none" viewBox="0 0 24 24" stroke="currentColor">
          <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" 
                d="M4 8V4m0 0h4M4 4l5 5m11-1V4m0 0h-4m4 0l-5 5M4 16v4m0 0h4m-4 0l5-5m11 5l-5-5m5 5v-4m0 4h-4" />
        </svg>
      </button>

      <!-- 关闭 -->
      <button
        class="window-btn h-full px-4 hover:bg-red-600 transition-colors group"
        title="关闭"
        @click="close"
      >
        <svg class="w-4 h-4 text-dark-400 group-hover:text-white" fill="none" viewBox="0 0 24 24" stroke="currentColor">
          <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M6 18L18 6M6 6l12 12" />
        </svg>
      </button>
    </div>
  </header>
</template>

<style scoped>
.titlebar {
  -webkit-app-region: drag;
}

.window-btn {
  -webkit-app-region: no-drag;
}
</style>


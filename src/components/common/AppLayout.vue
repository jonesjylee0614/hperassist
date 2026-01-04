<script setup lang="ts">
import { computed } from 'vue'
import { useRoute } from 'vue-router'
import AppSidebar from './AppSidebar.vue'
import AppTitlebar from './AppTitlebar.vue'

const route = useRoute()

const pageTitle = computed(() => {
  return (route.meta.title as string) || 'HyperAssist'
})
</script>

<template>
  <div class="app-layout h-screen flex flex-col bg-dark-900 overflow-hidden">
    <!-- 自定义标题栏 -->
    <AppTitlebar :title="pageTitle" />
    
    <!-- 主体内容 -->
    <div class="flex-1 flex overflow-hidden">
      <!-- 侧边栏 -->
      <AppSidebar />
      
      <!-- 主内容区 -->
      <main class="flex-1 overflow-auto">
        <slot />
      </main>
    </div>
  </div>
</template>


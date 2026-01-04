<script setup lang="ts">
import { onMounted, onUnmounted, computed } from 'vue'
import { useRoute } from 'vue-router'
import { useSettingsStore } from '@/stores/settings'
import { useHotkey } from '@/composables/useHotkey'
import LauncherOverlay from '@/components/launcher/LauncherOverlay.vue'
import AppSidebar from '@/components/common/AppSidebar.vue'
import AppTitlebar from '@/components/common/AppTitlebar.vue'

const route = useRoute()
const settingsStore = useSettingsStore()
const { registerGlobalHotkey, unregisterGlobalHotkey } = useHotkey()

const pageTitle = computed(() => {
  return (route.meta.title as string) || 'HyperAssist'
})

// 检查是否使用无布局模式
const useNoLayout = computed(() => {
  return route.meta.layout === 'none'
})

// 需要缓存的路由名称列表
const cachedViews = computed(() => {
  return ['inbox', 'today', 'search', 'timeline', 'insight', 'agent']
})

onMounted(async () => {
  // 初始化设置
  await settingsStore.init()
  
  // 注册全局热键 (Win+Space) - 仅在主窗口
  if (!useNoLayout.value) {
    await registerGlobalHotkey()
  }
})

onUnmounted(async () => {
  if (!useNoLayout.value) {
    await unregisterGlobalHotkey()
  }
})
</script>

<template>
  <!-- 无布局模式（AI Command / Web 模式） -->
  <template v-if="useNoLayout">
    <router-view />
  </template>
  
  <!-- 标准布局 -->
  <template v-else>
    <div class="app-container h-screen bg-dark-900 text-dark-100 overflow-hidden flex flex-col">
      <!-- 全局 Launcher 浮层 -->
      <LauncherOverlay />
      
      <!-- 固定的标题栏 -->
      <AppTitlebar :title="pageTitle" />
      
      <!-- 主体布局 -->
      <div class="flex-1 flex overflow-hidden">
        <!-- 固定的侧边栏 -->
        <AppSidebar />
        
        <!-- 内容区域 - 使用 KeepAlive 缓存组件状态 -->
        <main class="flex-1 overflow-auto">
          <router-view v-slot="{ Component, route: currentRoute }">
            <KeepAlive :include="cachedViews">
              <component 
                :is="Component" 
                :key="currentRoute.name"
              />
            </KeepAlive>
          </router-view>
        </main>
      </div>
    </div>
  </template>
</template>

<style>
/* 移除过渡动画以提升响应速度 */
/* 在桌面应用中，即时切换比动画更重要 */
</style>

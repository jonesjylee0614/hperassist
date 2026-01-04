<script setup lang="ts">
import { computed } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { useSettingsStore } from '@/stores/settings'

const route = useRoute()
const router = useRouter()
const settingsStore = useSettingsStore()

interface NavItem {
  name: string
  path: string
  icon: string
  label: string
}

const navItems: NavItem[] = [
  { name: 'inbox', path: '/inbox', icon: 'inbox', label: 'Inbox' },
  { name: 'today', path: '/today', icon: 'calendar', label: '今日' },
  { name: 'search', path: '/search', icon: 'search', label: '搜索' },
  { name: 'timeline', path: '/timeline', icon: 'clock', label: '时间轴' },
  { name: 'insight', path: '/insight', icon: 'chart', label: '洞察' },
  { name: 'agent', path: '/agent', icon: 'bot', label: 'Agent' },
  { name: 'ai-os', path: '/web', icon: 'ai', label: 'AI OS' },
]

const currentPath = computed(() => route.path)

function navigate(path: string) {
  router.push(path)
}

function openLauncher() {
  settingsStore.showLauncher()
}
</script>

<template>
  <aside class="sidebar w-56 bg-dark-850 border-r border-dark-700 flex flex-col">
    <!-- 快速输入按钮 -->
    <div class="p-4">
      <button
        class="w-full flex items-center gap-3 px-4 py-3 bg-brand-600 hover:bg-brand-500 
               text-white rounded-xl transition-all group"
        @click="openLauncher"
      >
        <svg class="w-5 h-5" fill="none" viewBox="0 0 24 24" stroke="currentColor">
          <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 4v16m8-8H4" />
        </svg>
        <span class="font-medium">快速记录</span>
        <kbd class="ml-auto px-1.5 py-0.5 bg-brand-700/50 rounded text-xs text-brand-200 
                    group-hover:bg-brand-600/50">
          Win+Space
        </kbd>
      </button>
    </div>

    <!-- 导航菜单 -->
    <nav class="flex-1 px-3 py-2 space-y-1">
      <button
        v-for="item in navItems"
        :key="item.name"
        class="nav-item w-full text-left"
        :class="{ 'nav-item-active': currentPath === item.path }"
        @click="navigate(item.path)"
      >
        <!-- 图标 -->
        <component :is="getIcon(item.icon)" class="w-5 h-5" />
        <span>{{ item.label }}</span>
      </button>
    </nav>

    <!-- 底部设置 -->
    <div class="p-3 border-t border-dark-700">
      <button
        class="nav-item w-full text-left"
        :class="{ 'nav-item-active': currentPath === '/settings' }"
        @click="navigate('/settings')"
      >
        <svg class="w-5 h-5" fill="none" viewBox="0 0 24 24" stroke="currentColor">
          <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" 
                d="M10.325 4.317c.426-1.756 2.924-1.756 3.35 0a1.724 1.724 0 002.573 1.066c1.543-.94 3.31.826 2.37 2.37a1.724 1.724 0 001.065 2.572c1.756.426 1.756 2.924 0 3.35a1.724 1.724 0 00-1.066 2.573c.94 1.543-.826 3.31-2.37 2.37a1.724 1.724 0 00-2.572 1.065c-.426 1.756-2.924 1.756-3.35 0a1.724 1.724 0 00-2.573-1.066c-1.543.94-3.31-.826-2.37-2.37a1.724 1.724 0 00-1.065-2.572c-1.756-.426-1.756-2.924 0-3.35a1.724 1.724 0 001.066-2.573c-.94-1.543.826-3.31 2.37-2.37.996.608 2.296.07 2.572-1.065z" />
          <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M15 12a3 3 0 11-6 0 3 3 0 016 0z" />
        </svg>
        <span>设置</span>
      </button>
    </div>
  </aside>
</template>

<script lang="ts">
// 图标组件映射
function getIcon(name: string) {
  const icons: Record<string, any> = {
    inbox: {
      template: `<svg fill="none" viewBox="0 0 24 24" stroke="currentColor">
        <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" 
              d="M20 13V6a2 2 0 00-2-2H6a2 2 0 00-2 2v7m16 0v5a2 2 0 01-2 2H6a2 2 0 01-2-2v-5m16 0h-2.586a1 1 0 00-.707.293l-2.414 2.414a1 1 0 01-.707.293h-3.172a1 1 0 01-.707-.293l-2.414-2.414A1 1 0 006.586 13H4" />
      </svg>`,
    },
    calendar: {
      template: `<svg fill="none" viewBox="0 0 24 24" stroke="currentColor">
        <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" 
              d="M8 7V3m8 4V3m-9 8h10M5 21h14a2 2 0 002-2V7a2 2 0 00-2-2H5a2 2 0 00-2 2v12a2 2 0 002 2z" />
      </svg>`,
    },
    search: {
      template: `<svg fill="none" viewBox="0 0 24 24" stroke="currentColor">
        <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" 
              d="M21 21l-6-6m2-5a7 7 0 11-14 0 7 7 0 0114 0z" />
      </svg>`,
    },
    clock: {
      template: `<svg fill="none" viewBox="0 0 24 24" stroke="currentColor">
        <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" 
              d="M12 8v4l3 3m6-3a9 9 0 11-18 0 9 9 0 0118 0z" />
      </svg>`,
    },
    chart: {
      template: `<svg fill="none" viewBox="0 0 24 24" stroke="currentColor">
        <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" 
              d="M9 19v-6a2 2 0 00-2-2H5a2 2 0 00-2 2v6a2 2 0 002 2h2a2 2 0 002-2zm0 0V9a2 2 0 012-2h2a2 2 0 012 2v10m-6 0a2 2 0 002 2h2a2 2 0 002-2m0 0V5a2 2 0 012-2h2a2 2 0 012 2v14a2 2 0 01-2 2h-2a2 2 0 01-2-2z" />
      </svg>`,
    },
    bot: {
      template: `<svg fill="none" viewBox="0 0 24 24" stroke="currentColor">
        <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" 
              d="M9.75 17L9 20l-1 1h8l-1-1-.75-3M3 13h18M5 17h14a2 2 0 002-2V5a2 2 0 00-2-2H5a2 2 0 00-2 2v10a2 2 0 002 2z" />
      </svg>`,
    },
    ai: {
      template: `<svg fill="none" viewBox="0 0 24 24" stroke="currentColor">
        <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" 
              d="M9.663 17h4.673M12 3v1m6.364 1.636l-.707.707M21 12h-1M4 12H3m3.343-5.657l-.707-.707m2.828 9.9a5 5 0 117.072 0l-.548.547A3.374 3.374 0 0014 18.469V19a2 2 0 11-4 0v-.531c0-.895-.356-1.754-.988-2.386l-.548-.547z" />
      </svg>`,
    },
  }
  return icons[name] || icons.inbox
}
</script>

<style scoped>
.bg-dark-850 {
  background-color: #141b2d;
}
</style>


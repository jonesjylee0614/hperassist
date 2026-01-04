import { createRouter, createWebHashHistory } from 'vue-router'
import type { RouteRecordRaw } from 'vue-router'

// 静态导入主要视图组件以避免懒加载延迟
// 这些是用户最常访问的页面，优先加载
import InboxView from '@/views/InboxView.vue'
import TodayView from '@/views/TodayView.vue'
import SearchView from '@/views/SearchView.vue'

const routes: RouteRecordRaw[] = [
  {
    path: '/',
    name: 'home',
    redirect: '/inbox',
  },
  {
    path: '/inbox',
    name: 'inbox',
    component: InboxView,  // 静态导入，无需等待
    meta: { title: 'Inbox', keepAlive: true },
  },
  {
    path: '/today',
    name: 'today',
    component: TodayView,  // 静态导入
    meta: { title: '今日', keepAlive: true },
  },
  {
    path: '/search',
    name: 'search',
    component: SearchView,  // 静态导入
    meta: { title: '搜索', keepAlive: true },
  },
  {
    path: '/timeline',
    name: 'timeline',
    component: () => import('@/views/TimelineView.vue'),
    meta: { title: '时间轴', keepAlive: true },
  },
  {
    path: '/insight',
    name: 'insight',
    component: () => import('@/views/InsightView.vue'),
    meta: { title: '洞察', keepAlive: true },
  },
  {
    path: '/agent',
    name: 'agent',
    component: () => import('@/views/AgentView.vue'),
    meta: { title: 'Agent', keepAlive: true },
  },
  {
    path: '/settings',
    name: 'settings',
    component: () => import('@/views/SettingsView.vue'),
    meta: { title: '设置', keepAlive: false },  // 设置页面不缓存，确保刷新
  },
  // AI Command 窗口专用路由
  {
    path: '/ai-command',
    name: 'ai-command',
    component: () => import('@/views/AICommandView.vue'),
    meta: { title: 'AI Command', layout: 'none' },  // 无布局
  },
  // Web 模式 AI 界面
  {
    path: '/web',
    name: 'web-ai',
    component: () => import('@/views/WebAIView.vue'),
    meta: { title: 'HyperAssist AI', layout: 'none' },
  },
]

const router = createRouter({
  // 使用 hash 模式，在 Tauri 中更稳定
  history: createWebHashHistory(),
  routes,
})

// 路由守卫 - 更新标题
router.beforeEach((to, _from, next) => {
  const title = to.meta.title as string | undefined
  document.title = title ? `${title} - HyperAssist` : 'HyperAssist'
  next()
})

export default router

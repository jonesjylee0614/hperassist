<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { LoadingSpinner } from '@/components/common'
import { invoke } from '@/api/bridge'

interface InsightData {
  totalEntries: number
  totalTasks: number
  completedTasks: number
  entriesByType: Record<string, number>
  recentTopics: string[]
  patterns: string[]
  weeklyStats: {
    date: string
    count: number
  }[]
}

const loading = ref(true)
const insights = ref<InsightData | null>(null)

onMounted(async () => {
  try {
    insights.value = await invoke<InsightData>('get_insights')
  } catch (e) {
    console.error('Failed to load insights:', e)
    // 使用模拟数据
    insights.value = {
      totalEntries: 128,
      totalTasks: 45,
      completedTasks: 32,
      entriesByType: {
        idea: 45,
        task: 38,
        diary: 25,
        knowledge: 15,
        emotion: 5,
      },
      recentTopics: ['产品设计', '技术架构', '个人成长', 'AI 应用'],
      patterns: [
        '你在下午 3-5 点的创造力最强',
        '本周比上周多记录了 23% 的想法',
        '有 3 个任务已经逾期，建议优先处理',
      ],
      weeklyStats: [
        { date: '周一', count: 12 },
        { date: '周二', count: 8 },
        { date: '周三', count: 15 },
        { date: '周四', count: 10 },
        { date: '周五', count: 18 },
        { date: '周六', count: 5 },
        { date: '周日', count: 7 },
      ],
    }
  } finally {
    loading.value = false
  }
})

function getTypeLabel(type: string) {
  const labels: Record<string, string> = {
    idea: '想法',
    task: '任务',
    diary: '日记',
    knowledge: '知识',
    emotion: '情绪',
  }
  return labels[type] || type
}

function getTypeColor(type: string) {
  const colors: Record<string, string> = {
    idea: 'bg-purple-500',
    task: 'bg-blue-500',
    diary: 'bg-green-500',
    knowledge: 'bg-yellow-500',
    emotion: 'bg-pink-500',
  }
  return colors[type] || 'bg-gray-500'
}
</script>

<template>
  <div class="insight-view h-full flex flex-col">
      <!-- 页面标题 -->
      <header class="px-6 py-4 border-b border-dark-800">
        <h1 class="text-xl font-semibold text-dark-100">洞察</h1>
        <p class="text-sm text-dark-500 mt-1">
          了解你的思考模式与行为习惯
        </p>
      </header>

      <!-- 内容区域 -->
      <div class="flex-1 overflow-auto p-6">
        <!-- 加载中 -->
        <div v-if="loading" class="flex justify-center py-12">
          <LoadingSpinner text="分析中..." />
        </div>

        <div v-else-if="insights" class="space-y-6">
          <!-- 统计概览 -->
          <div class="grid grid-cols-2 md:grid-cols-4 gap-4">
            <div class="card text-center">
              <p class="text-3xl font-bold text-brand-500">{{ insights.totalEntries }}</p>
              <p class="text-sm text-dark-400 mt-1">总记录</p>
            </div>
            <div class="card text-center">
              <p class="text-3xl font-bold text-security-personal">{{ insights.totalTasks }}</p>
              <p class="text-sm text-dark-400 mt-1">总任务</p>
            </div>
            <div class="card text-center">
              <p class="text-3xl font-bold text-security-public">{{ insights.completedTasks }}</p>
              <p class="text-sm text-dark-400 mt-1">已完成</p>
            </div>
            <div class="card text-center">
              <p class="text-3xl font-bold text-security-secret">
                {{ Math.round((insights.completedTasks / insights.totalTasks) * 100) }}%
              </p>
              <p class="text-sm text-dark-400 mt-1">完成率</p>
            </div>
          </div>

          <!-- 内容分布 -->
          <div class="card">
            <h2 class="text-lg font-semibold text-dark-100 mb-4">内容分布</h2>
            <div class="space-y-3">
              <div 
                v-for="(count, type) in insights.entriesByType" 
                :key="type"
                class="flex items-center gap-3"
              >
                <span class="w-16 text-sm text-dark-400">{{ getTypeLabel(type as string) }}</span>
                <div class="flex-1 h-4 bg-dark-700 rounded-full overflow-hidden">
                  <div 
                    class="h-full rounded-full transition-all duration-500"
                    :class="getTypeColor(type as string)"
                    :style="{ width: `${(count / insights.totalEntries) * 100}%` }"
                  />
                </div>
                <span class="w-10 text-sm text-dark-400 text-right">{{ count }}</span>
              </div>
            </div>
          </div>

          <!-- 本周活动 -->
          <div class="card">
            <h2 class="text-lg font-semibold text-dark-100 mb-4">本周活动</h2>
            <div class="flex items-end justify-between h-32 gap-2">
              <div 
                v-for="stat in insights.weeklyStats" 
                :key="stat.date"
                class="flex-1 flex flex-col items-center gap-2"
              >
                <div 
                  class="w-full bg-brand-600 rounded-t transition-all duration-500"
                  :style="{ height: `${(stat.count / 20) * 100}%` }"
                />
                <span class="text-xs text-dark-500">{{ stat.date }}</span>
              </div>
            </div>
          </div>

          <!-- 模式识别 -->
          <div class="card">
            <h2 class="text-lg font-semibold text-dark-100 mb-4 flex items-center gap-2">
              <svg class="w-5 h-5 text-security-secret" fill="none" viewBox="0 0 24 24" stroke="currentColor">
                <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" 
                      d="M9.663 17h4.673M12 3v1m6.364 1.636l-.707.707M21 12h-1M4 12H3m3.343-5.657l-.707-.707m2.828 9.9a5 5 0 117.072 0l-.548.547A3.374 3.374 0 0014 18.469V19a2 2 0 11-4 0v-.531c0-.895-.356-1.754-.988-2.386l-.548-.547z" />
              </svg>
              模式发现
            </h2>
            <ul class="space-y-3">
              <li 
                v-for="(pattern, index) in insights.patterns" 
                :key="index"
                class="flex items-start gap-3 p-3 bg-dark-700/50 rounded-lg"
              >
                <span class="text-brand-500">💡</span>
                <span class="text-dark-300">{{ pattern }}</span>
              </li>
            </ul>
          </div>

          <!-- 热门主题 -->
          <div class="card">
            <h2 class="text-lg font-semibold text-dark-100 mb-4">近期主题</h2>
            <div class="flex flex-wrap gap-2">
              <span 
                v-for="topic in insights.recentTopics" 
                :key="topic"
                class="px-3 py-1.5 bg-dark-700 text-dark-300 rounded-lg text-sm"
              >
                {{ topic }}
              </span>
            </div>
          </div>
        </div>
      </div>
  </div>
</template>


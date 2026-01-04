<script setup lang="ts">
import { onMounted, computed } from 'vue'
import { useTaskStore } from '@/stores/task'
import { useEntryStore } from '@/stores/entry'
import { LoadingSpinner } from '@/components/common'

const taskStore = useTaskStore()
const entryStore = useEntryStore()

const todayTasks = computed(() => taskStore.todayTasks)
const todayEntries = computed(() => entryStore.todayEntries)
const loading = computed(() => taskStore.loading)
const todaySchedule = computed(() => taskStore.todaySchedule)

onMounted(async () => {
  await Promise.all([
    taskStore.fetchTasks(),
    taskStore.fetchTodaySchedule(),
    entryStore.fetchEntries(),
  ])
})

function formatTime(timestamp?: number) {
  if (!timestamp) return ''
  return new Date(timestamp).toLocaleTimeString('zh-CN', {
    hour: '2-digit',
    minute: '2-digit',
  })
}

const greeting = computed(() => {
  const hour = new Date().getHours()
  if (hour < 6) return '夜深了'
  if (hour < 9) return '早上好'
  if (hour < 12) return '上午好'
  if (hour < 14) return '中午好'
  if (hour < 18) return '下午好'
  if (hour < 22) return '晚上好'
  return '夜深了'
})

const todayDate = computed(() => {
  return new Date().toLocaleDateString('zh-CN', {
    year: 'numeric',
    month: 'long',
    day: 'numeric',
    weekday: 'long',
  })
})
</script>

<template>
  <div class="today-view h-full flex flex-col">
      <!-- 问候语 -->
      <header class="px-6 py-8 border-b border-dark-800">
        <h1 class="text-3xl font-bold text-dark-100">{{ greeting }}</h1>
        <p class="text-dark-400 mt-2">{{ todayDate }}</p>
      </header>

      <div class="flex-1 overflow-auto p-6">
        <!-- 加载中 -->
        <div v-if="loading" class="flex justify-center py-8">
          <LoadingSpinner text="加载今日数据..." />
        </div>

        <div v-else class="grid grid-cols-1 lg:grid-cols-2 gap-6">
          <!-- 今日任务 -->
          <section class="card">
            <h2 class="text-lg font-semibold text-dark-100 mb-4 flex items-center gap-2">
              <svg class="w-5 h-5 text-brand-500" fill="none" viewBox="0 0 24 24" stroke="currentColor">
                <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" 
                      d="M9 5H7a2 2 0 00-2 2v12a2 2 0 002 2h10a2 2 0 002-2V7a2 2 0 00-2-2h-2M9 5a2 2 0 002 2h2a2 2 0 002-2M9 5a2 2 0 012-2h2a2 2 0 012 2m-6 9l2 2 4-4" />
              </svg>
              今日任务
            </h2>

            <div v-if="todayTasks.length === 0" class="text-center py-8">
              <p class="text-dark-500">今天暂无任务</p>
            </div>

            <div v-else class="space-y-3">
              <div
                v-for="task in todayTasks"
                :key="task.id"
                class="flex items-center gap-3 p-3 bg-dark-700/50 rounded-lg"
              >
                <input
                  type="checkbox"
                  :checked="task.status === 'completed'"
                  class="w-4 h-4 rounded border-dark-600 text-brand-500 focus:ring-brand-500"
                  @change="taskStore.completeTask(task.id)"
                />
                <div class="flex-1 min-w-0">
                  <p 
                    class="text-dark-200 truncate"
                    :class="{ 'line-through text-dark-500': task.status === 'completed' }"
                  >
                    {{ task.title }}
                  </p>
                  <p v-if="task.dueDate" class="text-xs text-dark-500 mt-0.5">
                    截止：{{ formatTime(task.dueDate) }}
                  </p>
                </div>
              </div>
            </div>
          </section>

          <!-- 今日记录 -->
          <section class="card">
            <h2 class="text-lg font-semibold text-dark-100 mb-4 flex items-center gap-2">
              <svg class="w-5 h-5 text-security-personal" fill="none" viewBox="0 0 24 24" stroke="currentColor">
                <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" 
                      d="M11 5H6a2 2 0 00-2 2v11a2 2 0 002 2h11a2 2 0 002-2v-5m-1.414-9.414a2 2 0 112.828 2.828L11.828 15H9v-2.828l8.586-8.586z" />
              </svg>
              今日记录
              <span class="ml-auto text-sm font-normal text-dark-500">
                {{ todayEntries.length }} 条
              </span>
            </h2>

            <div v-if="todayEntries.length === 0" class="text-center py-8">
              <p class="text-dark-500">今天还没有记录</p>
            </div>

            <div v-else class="space-y-3 max-h-64 overflow-auto">
              <div
                v-for="entry in todayEntries"
                :key="entry.id"
                class="p-3 bg-dark-700/50 rounded-lg"
              >
                <p class="text-dark-200 text-sm line-clamp-2">{{ entry.content }}</p>
                <p class="text-xs text-dark-500 mt-1">
                  {{ new Date(entry.createdAt).toLocaleTimeString('zh-CN', { hour: '2-digit', minute: '2-digit' }) }}
                </p>
              </div>
            </div>
          </section>

          <!-- 洞察卡片 -->
          <section v-if="todaySchedule?.insights?.length" class="card lg:col-span-2">
            <h2 class="text-lg font-semibold text-dark-100 mb-4 flex items-center gap-2">
              <svg class="w-5 h-5 text-security-secret" fill="none" viewBox="0 0 24 24" stroke="currentColor">
                <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" 
                      d="M9.663 17h4.673M12 3v1m6.364 1.636l-.707.707M21 12h-1M4 12H3m3.343-5.657l-.707-.707m2.828 9.9a5 5 0 117.072 0l-.548.547A3.374 3.374 0 0014 18.469V19a2 2 0 11-4 0v-.531c0-.895-.356-1.754-.988-2.386l-.548-.547z" />
              </svg>
              今日洞察
            </h2>
            <ul class="space-y-2">
              <li 
                v-for="(insight, index) in todaySchedule.insights" 
                :key="index"
                class="flex items-start gap-2 text-sm text-dark-300"
              >
                <span class="text-brand-500">•</span>
                {{ insight }}
              </li>
            </ul>
          </section>
        </div>
      </div>
  </div>
</template>


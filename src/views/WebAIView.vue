<script setup lang="ts">
import { ref, onMounted, nextTick, watch } from 'vue'

const API_BASE = 'http://localhost:3721'

const inputRef = ref<HTMLInputElement | null>(null)
const inputContent = ref('')
const isProcessing = ref(false)
const messages = ref<{
  role: 'user' | 'assistant'
  content: string
  timestamp: number
  data?: any
  suggestions?: string[]
}[]>([])
const connectionStatus = ref<'connected' | 'disconnected' | 'checking'>('checking')

// 检查服务连接
async function checkConnection() {
  connectionStatus.value = 'checking'
  try {
    const response = await fetch(`${API_BASE}/api/health`)
    if (response.ok) {
      connectionStatus.value = 'connected'
    } else {
      connectionStatus.value = 'disconnected'
    }
  } catch {
    connectionStatus.value = 'disconnected'
  }
}

onMounted(async () => {
  await checkConnection()
  focusInput()
})

function focusInput() {
  nextTick(() => {
    inputRef.value?.focus()
  })
}

async function handleSubmit() {
  const content = inputContent.value.trim()
  if (!content || isProcessing.value) return

  // 添加用户消息
  messages.value.push({
    role: 'user',
    content,
    timestamp: Date.now(),
  })
  
  inputContent.value = ''
  isProcessing.value = true

  try {
    // 调用 AI 接口 v2（基于 SkillRouter）
    const response = await fetch(`${API_BASE}/api/ai/chat/v2`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ input: content }),
    })

    if (response.ok) {
      const result = await response.json()
      
      // 处理澄清决策
      if (result.decision?.type === 'Clarify') {
        const options = result.decision.options || []
        const optionsText = options.length > 0 
          ? `\n\n选项：\n${options.map((o: any, i: number) => `${i + 1}. ${o.skill_name}`).join('\n')}`
          : ''
        messages.value.push({
          role: 'assistant',
          content: result.message + optionsText,
          timestamp: Date.now(),
          data: result.data,
          suggestions: result.suggestions || options.map((o: any) => o.example).filter(Boolean),
        })
      } else {
        // Execute 或 Chat 决策
        const displayContent = result.message || '已处理'
        messages.value.push({
          role: 'assistant',
          content: displayContent,
          timestamp: Date.now(),
          data: result.data,
          suggestions: result.suggestions,
        })
      }
    } else {
      const error = await response.text()
      messages.value.push({
        role: 'assistant',
        content: `错误: ${error}`,
        timestamp: Date.now(),
      })
    }
  } catch (e) {
    messages.value.push({
      role: 'assistant',
      content: `无法连接到服务: ${e}`,
      timestamp: Date.now(),
    })
  } finally {
    isProcessing.value = false
    focusInput()
  }
}

function handleKeydown(event: KeyboardEvent) {
  if (event.key === 'Enter' && !event.shiftKey) {
    event.preventDefault()
    handleSubmit()
  }
}

function formatTime(timestamp: number): string {
  return new Date(timestamp).toLocaleTimeString('zh-CN', { 
    hour: '2-digit', 
    minute: '2-digit' 
  })
}

function clearMessages() {
  messages.value = []
}

// 滚动到底部
watch(messages, () => {
  nextTick(() => {
    const container = document.querySelector('.messages-container')
    if (container) {
      container.scrollTop = container.scrollHeight
    }
  })
}, { deep: true })
</script>

<template>
  <div class="web-ai-view min-h-screen bg-gradient-to-br from-dark-950 via-dark-900 to-dark-950 flex flex-col">
    <!-- 顶部栏 -->
    <header class="flex-shrink-0 border-b border-dark-800/50 backdrop-blur-sm bg-dark-900/80">
      <div class="max-w-4xl mx-auto px-4 py-4 flex items-center justify-between">
        <div class="flex items-center gap-3">
          <!-- Logo -->
          <div class="w-10 h-10 rounded-xl bg-gradient-to-br from-brand-500 to-purple-600 flex items-center justify-center">
            <svg class="w-6 h-6 text-white" fill="none" viewBox="0 0 24 24" stroke="currentColor">
              <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" 
                d="M9.663 17h4.673M12 3v1m6.364 1.636l-.707.707M21 12h-1M4 12H3m3.343-5.657l-.707-.707m2.828 9.9a5 5 0 117.072 0l-.548.547A3.374 3.374 0 0014 18.469V19a2 2 0 11-4 0v-.531c0-.895-.356-1.754-.988-2.386l-.548-.547z" />
            </svg>
          </div>
          <div>
            <h1 class="text-xl font-semibold text-dark-100">HyperAssist</h1>
            <p class="text-xs text-dark-500">AI 命令中心</p>
          </div>
        </div>
        
        <!-- 状态 -->
        <div class="flex items-center gap-4">
          <div class="flex items-center gap-2 text-sm">
            <span 
              class="w-2 h-2 rounded-full"
              :class="{
                'bg-green-500': connectionStatus === 'connected',
                'bg-yellow-500 animate-pulse': connectionStatus === 'checking',
                'bg-red-500': connectionStatus === 'disconnected',
              }"
            />
            <span class="text-dark-400">
              {{ connectionStatus === 'connected' ? '已连接' : 
                 connectionStatus === 'checking' ? '检查中...' : '未连接' }}
            </span>
          </div>
          <button 
            class="text-dark-400 hover:text-dark-200 text-sm"
            @click="clearMessages"
          >
            清除
          </button>
        </div>
      </div>
    </header>

    <!-- 消息列表 -->
    <div class="flex-1 overflow-hidden">
      <div class="messages-container h-full overflow-y-auto">
        <div class="max-w-4xl mx-auto px-4 py-6 space-y-4">
          <!-- 欢迎消息 -->
          <div v-if="messages.length === 0" class="text-center py-20">
            <div class="w-20 h-20 mx-auto mb-6 rounded-2xl bg-gradient-to-br from-brand-500/20 to-purple-600/20 flex items-center justify-center">
              <svg class="w-10 h-10 text-brand-400" fill="none" viewBox="0 0 24 24" stroke="currentColor">
                <path stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" 
                  d="M9.663 17h4.673M12 3v1m6.364 1.636l-.707.707M21 12h-1M4 12H3m3.343-5.657l-.707-.707m2.828 9.9a5 5 0 117.072 0l-.548.547A3.374 3.374 0 0014 18.469V19a2 2 0 11-4 0v-.531c0-.895-.356-1.754-.988-2.386l-.548-.547z" />
              </svg>
            </div>
            <h2 class="text-2xl font-semibold text-dark-100 mb-2">欢迎使用 HyperAssist</h2>
            <p class="text-dark-400 mb-8 max-w-md mx-auto">
              你的 AI 助手，可以帮你记录想法、搜索信息、管理任务，以及更多。
            </p>
            
            <!-- 快捷操作 -->
            <div class="flex flex-wrap justify-center gap-3">
              <button 
                v-for="suggestion in ['记录一个想法', '搜索最近的笔记', '创建一个任务', '帮助']"
                :key="suggestion"
                class="px-4 py-2 rounded-lg bg-dark-800 hover:bg-dark-700 text-dark-300 text-sm transition-colors"
                @click="inputContent = suggestion; handleSubmit()"
              >
                {{ suggestion }}
              </button>
            </div>
          </div>
          
          <!-- 消息列表 -->
          <div 
            v-for="(msg, idx) in messages" 
            :key="idx"
            class="flex gap-3"
            :class="msg.role === 'user' ? 'justify-end' : 'justify-start'"
          >
            <!-- AI 头像 -->
            <div 
              v-if="msg.role === 'assistant'"
              class="flex-shrink-0 w-8 h-8 rounded-lg bg-gradient-to-br from-brand-500 to-purple-600 flex items-center justify-center"
            >
              <svg class="w-4 h-4 text-white" fill="none" viewBox="0 0 24 24" stroke="currentColor">
                <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" 
                  d="M9.663 17h4.673M12 3v1m6.364 1.636l-.707.707M21 12h-1M4 12H3m3.343-5.657l-.707-.707m2.828 9.9a5 5 0 117.072 0l-.548.547A3.374 3.374 0 0014 18.469V19a2 2 0 11-4 0v-.531c0-.895-.356-1.754-.988-2.386l-.548-.547z" />
              </svg>
            </div>
            
            <!-- 消息内容 -->
            <div 
              class="max-w-[80%] rounded-2xl px-4 py-3"
              :class="msg.role === 'user' 
                ? 'bg-brand-600 text-white rounded-br-md' 
                : 'bg-dark-800 text-dark-100 rounded-bl-md'"
            >
              <p class="whitespace-pre-wrap text-sm">{{ msg.content }}</p>
              
              <!-- 建议按钮 -->
              <div v-if="msg.role === 'assistant' && msg.suggestions?.length" class="mt-3 flex flex-wrap gap-2">
                <button
                  v-for="suggestion in msg.suggestions"
                  :key="suggestion"
                  class="px-3 py-1 text-xs bg-dark-700/50 hover:bg-dark-600 rounded-lg text-dark-300 transition-colors border border-dark-600/50"
                  @click="inputContent = suggestion; handleSubmit()"
                >
                  {{ suggestion }}
                </button>
              </div>
              
              <span class="text-xs opacity-50 mt-2 block">
                {{ formatTime(msg.timestamp) }}
              </span>
            </div>
            
            <!-- 用户头像 -->
            <div 
              v-if="msg.role === 'user'"
              class="flex-shrink-0 w-8 h-8 rounded-lg bg-dark-700 flex items-center justify-center"
            >
              <svg class="w-4 h-4 text-dark-300" fill="none" viewBox="0 0 24 24" stroke="currentColor">
                <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" 
                  d="M16 7a4 4 0 11-8 0 4 4 0 018 0zM12 14a7 7 0 00-7 7h14a7 7 0 00-7-7z" />
              </svg>
            </div>
          </div>
          
          <!-- 加载中 -->
          <div v-if="isProcessing" class="flex gap-3">
            <div class="flex-shrink-0 w-8 h-8 rounded-lg bg-gradient-to-br from-brand-500 to-purple-600 flex items-center justify-center">
              <svg class="w-4 h-4 text-white animate-spin" fill="none" viewBox="0 0 24 24">
                <circle class="opacity-25" cx="12" cy="12" r="10" stroke="currentColor" stroke-width="4"></circle>
                <path class="opacity-75" fill="currentColor" d="M4 12a8 8 0 018-8V0C5.373 0 0 5.373 0 12h4zm2 5.291A7.962 7.962 0 014 12H0c0 3.042 1.135 5.824 3 7.938l3-2.647z"></path>
              </svg>
            </div>
            <div class="bg-dark-800 rounded-2xl rounded-bl-md px-4 py-3">
              <div class="flex gap-1">
                <span class="w-2 h-2 bg-dark-500 rounded-full animate-bounce"></span>
                <span class="w-2 h-2 bg-dark-500 rounded-full animate-bounce" style="animation-delay: 0.1s"></span>
                <span class="w-2 h-2 bg-dark-500 rounded-full animate-bounce" style="animation-delay: 0.2s"></span>
              </div>
            </div>
          </div>
        </div>
      </div>
    </div>

    <!-- 输入区域 -->
    <div class="flex-shrink-0 border-t border-dark-800/50 backdrop-blur-sm bg-dark-900/80">
      <div class="max-w-4xl mx-auto px-4 py-4">
        <div class="flex gap-3 items-end">
          <div class="flex-1 relative">
            <input
              ref="inputRef"
              v-model="inputContent"
              type="text"
              class="w-full px-4 py-3 bg-dark-800 border border-dark-700 rounded-xl text-dark-100 placeholder-dark-500 focus:outline-none focus:border-brand-500 transition-colors"
              placeholder="输入消息..."
              :disabled="isProcessing || connectionStatus === 'disconnected'"
              @keydown="handleKeydown"
            />
          </div>
          <button
            class="flex-shrink-0 w-12 h-12 rounded-xl bg-brand-600 hover:bg-brand-500 disabled:opacity-50 disabled:cursor-not-allowed flex items-center justify-center transition-colors"
            :disabled="!inputContent.trim() || isProcessing || connectionStatus === 'disconnected'"
            @click="handleSubmit"
          >
            <svg class="w-5 h-5 text-white" fill="none" viewBox="0 0 24 24" stroke="currentColor">
              <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 19l9 2-9-18-9 18 9-2zm0 0v-8" />
            </svg>
          </button>
        </div>
        
        <p class="text-xs text-dark-500 mt-2 text-center">
          试试: "记一个想法" | "我有什么任务" | "找找关于XX的内容"
        </p>
      </div>
    </div>
  </div>
</template>

<style scoped>
.web-ai-view {
  font-family: 'Inter', -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif;
}

.messages-container {
  scrollbar-width: thin;
  scrollbar-color: rgba(255, 255, 255, 0.1) transparent;
}

.messages-container::-webkit-scrollbar {
  width: 6px;
}

.messages-container::-webkit-scrollbar-track {
  background: transparent;
}

.messages-container::-webkit-scrollbar-thumb {
  background-color: rgba(255, 255, 255, 0.1);
  border-radius: 3px;
}
</style>


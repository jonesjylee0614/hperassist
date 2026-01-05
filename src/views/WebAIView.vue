<script setup lang="ts">
/**
 * WebAIView - P0-1 重构
 * 
 * 已从 FSM API 迁移到 v2 API（与 AgentView 统一入口）
 * 保留原有 UI/UX，但数据源改为 llmStore.send()
 */
import { ref, onMounted, nextTick, watch, computed } from 'vue'
import { useLLMStore } from '@/stores/llm'
import type { ClarificationInfo, ConfirmationInfo } from '@/types'

const API_BASE = 'http://localhost:3721'

// 使用 LLM Store（v2 API 入口）
const llmStore = useLLMStore()

const inputRef = ref<HTMLInputElement | null>(null)
const inputContent = ref('')
const isProcessing = computed(() => llmStore.loading)
const connectionStatus = ref<'connected' | 'disconnected' | 'checking'>('checking')

// 消息列表（从 llmStore 获取并转换格式）
const messages = computed(() => {
  return llmStore.messages.map(msg => {
    // 判断消息类型
    let type: 'clarification' | 'confirmation' | 'result' | 'chat' | 'error' | undefined
    
    if (msg.role === 'assistant') {
      const data = msg.data as Record<string, unknown> | undefined
      if (data?.type === 'clarify') {
        type = 'clarification'
      } else if (data?.requiresConfirmation) {
        type = 'confirmation'
      } else if (msg.content.includes('失败') || msg.content.includes('错误')) {
        type = 'error'
      } else {
        type = 'result'
      }
    }
    
    return {
      role: msg.role as 'user' | 'assistant',
      content: msg.content,
      timestamp: msg.timestamp,
      data: msg.data,
      suggestions: msg.suggestions,
      type,
    }
  })
})

// 澄清/确认状态（从最后一条消息推断）- 保留备用
const _pendingClarification = computed<ClarificationInfo | null>(() => {
  const lastMsg = llmStore.lastMessage
  if (lastMsg?.role === 'assistant') {
    const data = lastMsg.data as Record<string, unknown> | undefined
    if (data?.type === 'clarify' && data?.options) {
      const options = data.options as Array<{ example?: string; label?: string }>
      return {
        question: lastMsg.content,
        options: options.map(o => o.example || o.label || ''),
        clarificationType: 'intent',
      }
    }
  }
  return null
})

const _pendingConfirmation = computed<ConfirmationInfo | null>(() => {
  const lastMsg = llmStore.lastMessage
  if (lastMsg?.role === 'assistant') {
    const data = lastMsg.data as Record<string, unknown> | undefined
    if (data?.requiresConfirmation) {
      return {
        message: lastMsg.content,
        riskLevel: 'medium',
        changesSummary: [],
      }
    }
  }
  return null
})

// 暴露给模板使用（如果需要）
void _pendingClarification
void _pendingConfirmation

// 模拟 activeFlow（v2 不支持，但保留 UI 兼容）
const activeFlow = computed(() => {
  if (llmStore.listMeta?.selectable) {
    return {
      currentStep: llmStore.listMeta.current_page || 1,
      totalSteps: Math.ceil((llmStore.listMeta.total || 0) / 10),
    }
  }
  return null
})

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
  await llmStore.checkAvailability()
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

  inputContent.value = ''

  try {
    // P0-1: 使用 v2 API（与 AgentView 统一）
    await llmStore.send(content)
  } catch (e) {
    console.error('[WebAIView] Send failed:', e)
  } finally {
    focusInput()
  }
}

// 处理建议点击
async function handleSuggestionClick(suggestion: string) {
  const lastMsg = messages.value.filter(m => m.role === 'assistant').slice(-1)[0]
  
  if (lastMsg?.type === 'clarification') {
    // 澄清选择 - 直接发送选择作为输入
    inputContent.value = suggestion
    await handleSubmit()
  } else if (lastMsg?.type === 'confirmation') {
    // 确认选择
    const isConfirm = suggestion === '确认执行' || suggestion === '确认' || suggestion === '是'
    inputContent.value = isConfirm ? '确认' : '取消'
    await handleSubmit()
  } else {
    // 普通建议，作为新输入处理
    inputContent.value = suggestion
    await handleSubmit()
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
  llmStore.clearMessages()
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
            <p class="text-xs text-dark-500">AI 命令中心 · v2</p>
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
          
          <!-- 列表上下文显示 -->
          <div v-if="activeFlow" class="flex items-center gap-2 text-sm text-brand-400">
            <span class="w-2 h-2 rounded-full bg-brand-400 animate-pulse" />
            <span>Page: {{ activeFlow.currentStep }}/{{ activeFlow.totalSteps }}</span>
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
              你的 AI 助手，现已统一使用 v2 API，与 AgentView 共享同一入口。
            </p>
            
            <!-- 快捷操作 -->
            <div class="flex flex-wrap justify-center gap-3">
              <button 
                v-for="suggestion in ['查看我的任务', '创建任务 跑步', '记录一个想法', '帮助']"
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
              class="flex-shrink-0 w-8 h-8 rounded-lg flex items-center justify-center"
              :class="{
                'bg-gradient-to-br from-brand-500 to-purple-600': msg.type !== 'error',
                'bg-red-600': msg.type === 'error',
              }"
            >
              <svg v-if="msg.type === 'clarification'" class="w-4 h-4 text-white" fill="none" viewBox="0 0 24 24" stroke="currentColor">
                <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M8.228 9c.549-1.165 2.03-2 3.772-2 2.21 0 4 1.343 4 3 0 1.4-1.278 2.575-3.006 2.907-.542.104-.994.54-.994 1.093m0 3h.01M21 12a9 9 0 11-18 0 9 9 0 0118 0z" />
              </svg>
              <svg v-else-if="msg.type === 'confirmation'" class="w-4 h-4 text-white" fill="none" viewBox="0 0 24 24" stroke="currentColor">
                <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 9v2m0 4h.01m-6.938 4h13.856c1.54 0 2.502-1.667 1.732-3L13.732 4c-.77-1.333-2.694-1.333-3.464 0L3.34 16c-.77 1.333.192 3 1.732 3z" />
              </svg>
              <svg v-else-if="msg.type === 'error'" class="w-4 h-4 text-white" fill="none" viewBox="0 0 24 24" stroke="currentColor">
                <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M6 18L18 6M6 6l12 12" />
              </svg>
              <svg v-else class="w-4 h-4 text-white" fill="none" viewBox="0 0 24 24" stroke="currentColor">
                <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" 
                  d="M9.663 17h4.673M12 3v1m6.364 1.636l-.707.707M21 12h-1M4 12H3m3.343-5.657l-.707-.707m2.828 9.9a5 5 0 117.072 0l-.548.547A3.374 3.374 0 0014 18.469V19a2 2 0 11-4 0v-.531c0-.895-.356-1.754-.988-2.386l-.548-.547z" />
              </svg>
            </div>
            
            <!-- 消息内容 -->
            <div 
              class="max-w-[80%] rounded-2xl px-4 py-3"
              :class="{
                'bg-brand-600 text-white rounded-br-md': msg.role === 'user',
                'bg-dark-800 text-dark-100 rounded-bl-md': msg.role === 'assistant' && msg.type !== 'error',
                'bg-red-900/50 text-red-200 rounded-bl-md border border-red-700/50': msg.role === 'assistant' && msg.type === 'error',
              }"
            >
              <!-- 澄清/确认标签 -->
              <div 
                v-if="msg.type === 'clarification' || msg.type === 'confirmation'"
                class="text-xs font-medium mb-2 pb-2 border-b border-dark-600/50"
                :class="msg.type === 'clarification' ? 'text-brand-400' : 'text-yellow-400'"
              >
                {{ msg.type === 'clarification' ? '🤔 需要澄清' : '⚠️ 请确认' }}
              </div>
              
              <p class="whitespace-pre-wrap text-sm">{{ msg.content }}</p>
              
              <!-- 变更摘要 -->
              <div v-if="(msg.data as Record<string, unknown>)?.changesSummary" class="mt-2 p-2 bg-dark-700/50 rounded-lg">
                <div class="text-xs text-dark-400 mb-1">将执行的变更:</div>
                <ul class="text-xs text-dark-300">
                  <li v-for="(change, i) in ((msg.data as Record<string, unknown>).changesSummary as string[])" :key="i" class="pl-2">→ {{ change }}</li>
                </ul>
              </div>
              
              <!-- 建议按钮 -->
              <div v-if="msg.role === 'assistant' && msg.suggestions?.length" class="mt-3 flex flex-wrap gap-2">
                <button
                  v-for="suggestion in msg.suggestions"
                  :key="suggestion"
                  class="px-3 py-1 text-xs rounded-lg transition-colors border"
                  :class="{
                    'bg-brand-600/30 hover:bg-brand-600/50 text-brand-200 border-brand-500/50': msg.type === 'clarification',
                    'bg-yellow-600/30 hover:bg-yellow-600/50 text-yellow-200 border-yellow-500/50': msg.type === 'confirmation',
                    'bg-dark-700/50 hover:bg-dark-600 text-dark-300 border-dark-600/50': !msg.type || msg.type === 'result' || msg.type === 'chat',
                  }"
                  @click="handleSuggestionClick(suggestion)"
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
          试试: "查看我的任务" | "创建任务 跑步" | "记录一个想法"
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

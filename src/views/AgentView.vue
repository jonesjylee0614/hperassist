<script setup lang="ts">
import { ref, computed, nextTick, onMounted, watch } from 'vue'
import { useLLMStore } from '@/stores/llm'
import { LoadingSpinner, DynamicFormModal } from '@/components/common'
import type { FormSchema } from '@/types/skill'
import type { FormSubmitResult } from '@/components/common/DynamicFormModal.vue'

const API_BASE = 'http://localhost:3721'

const llmStore = useLLMStore()

const inputMessage = ref('')
const chatContainer = ref<HTMLElement | null>(null)
const messages = computed(() => llmStore.messages)
const loading = computed(() => llmStore.loading)

// 动态表单状态
const showFormModal = ref(false)
const currentFormSchema = ref<FormSchema | null>(null)

// 日志弹窗状态
const showTraceModal = ref(false)
const currentTraceData = ref<any>(null)
const isLoadingTrace = ref(false)
const copySuccess = ref(false)

// 检查 LLM 可用性
onMounted(async () => {
  await llmStore.checkAvailability()
})

// 监听消息变化，自动滚动到底部
watch(messages, async () => {
  await nextTick()
  scrollToBottom()
}, { deep: true })

function scrollToBottom() {
  if (chatContainer.value) {
    chatContainer.value.scrollTop = chatContainer.value.scrollHeight
  }
}

async function sendMessage() {
  const content = inputMessage.value.trim()
  console.log('[AgentView] sendMessage called, content:', content)
  
  if (!content || loading.value) {
    console.log('[AgentView] Ignoring: empty content or already loading')
    return
  }

  inputMessage.value = ''
  console.log('[AgentView] Calling llmStore.send...')
  
  try {
    await llmStore.send(content)
    console.log('[AgentView] llmStore.send completed')
  } catch (e) {
    console.error('[AgentView] Error in llmStore.send:', e)
  }
}

function handleKeydown(event: KeyboardEvent) {
  if (event.key === 'Enter' && !event.shiftKey) {
    event.preventDefault()
    sendMessage()
  }
}

function clearChat() {
  llmStore.clearMessages()
}

function formatTime(timestamp: number) {
  return new Date(timestamp).toLocaleTimeString('zh-CN', {
    hour: '2-digit',
    minute: '2-digit',
  })
}

// 处理建议点击
function handleSuggestionClick(suggestion: string) {
  // 检查是否有对应的表单动作
  const lastMessage = messages.value[messages.value.length - 1]
  if (lastMessage?.formAction && lastMessage.formAction.trigger === suggestion) {
    // 显示表单
    currentFormSchema.value = lastMessage.formAction.form_schema
    showFormModal.value = true
  } else {
    // 直接发送建议作为输入
    inputMessage.value = suggestion
    sendMessage()
  }
}

// 处理表单提交
async function handleFormSubmit(result: FormSubmitResult) {
  console.log('[AgentView] Form submitted with result:', result)
  
  // P2-3: 使用真实执行结果刷新上下文
  // 添加一条包含真实数据的助手消息
  const messageContent = result.message || '操作已完成'
  
  // 直接添加助手消息，包含真实的返回数据
  llmStore.addMessage({
    id: crypto.randomUUID(),
    role: 'assistant',
    content: messageContent,
    timestamp: Date.now(),
    data: result.data,
    suggestions: generateFollowUpSuggestions(result),
  })
}

// P2-3: 根据执行结果生成后续建议
function generateFollowUpSuggestions(result: FormSubmitResult): string[] {
  const suggestions: string[] = []
  
  if (result.data) {
    // 根据返回数据类型生成建议
    if (result.data.task_id) {
      suggestions.push('查看任务列表', '设置提醒', '添加子任务')
    } else if (result.data.entry_id) {
      suggestions.push('查看所有记录', '搜索相关内容')
    } else {
      suggestions.push('继续操作')
    }
  }
  
  suggestions.push('还有什么可以帮您？')
  return suggestions
}

// 关闭表单
function closeFormModal() {
  showFormModal.value = false
  currentFormSchema.value = null
}

// 检查建议是否有对应的表单动作
function suggestionHasForm(suggestion: string): boolean {
  const lastMessage = messages.value[messages.value.length - 1]
  return lastMessage?.formAction?.trigger === suggestion
}

// ========== 日志追踪功能 ==========

// 获取当前会话的最新 trace
async function fetchLatestTrace() {
  const sessionId = llmStore.sessionId
  if (!sessionId) {
    console.warn('[AgentView] No session ID available')
    return
  }
  
  isLoadingTrace.value = true
  try {
    const response = await fetch(`${API_BASE}/api/traces/session/${sessionId}`)
    if (response.ok) {
      const data = await response.json()
      // 获取最新的 trace（第一个，因为按时间倒序）
      if (data.traces && data.traces.length > 0) {
        currentTraceData.value = data.traces[0]
      } else {
        currentTraceData.value = null
      }
    } else {
      console.error('[AgentView] Failed to fetch traces:', response.statusText)
    }
  } catch (e) {
    console.error('[AgentView] Error fetching traces:', e)
  } finally {
    isLoadingTrace.value = false
  }
}

// 打开日志弹窗
function openTraceModal() {
  showTraceModal.value = true
  fetchLatestTrace()
}

// 关闭日志弹窗
function closeTraceModal() {
  showTraceModal.value = false
  currentTraceData.value = null
  copySuccess.value = false
}

// 格式化 trace 为可读文本
function formatTraceForCopy(): string {
  if (!currentTraceData.value) return '暂无日志数据'
  
  const trace = currentTraceData.value
  const lines: string[] = []
  
  lines.push('=' .repeat(60))
  lines.push('HyperAssist 执行日志')
  lines.push('=' .repeat(60))
  lines.push('')
  lines.push(`会话 ID: ${trace.session_id}`)
  lines.push(`追踪 ID: ${trace.trace_id}`)
  lines.push(`开始时间: ${new Date(trace.start_time).toLocaleString('zh-CN')}`)
  if (trace.end_time) {
    lines.push(`结束时间: ${new Date(trace.end_time).toLocaleString('zh-CN')}`)
    lines.push(`执行耗时: ${trace.duration_ms}ms`)
  } else {
    lines.push('状态: 进行中...')
  }
  lines.push('')
  lines.push('-'.repeat(60))
  lines.push('事件链条:')
  lines.push('-'.repeat(60))
  
  if (trace.events && trace.events.length > 0) {
    trace.events.forEach((event: any, idx: number) => {
      lines.push('')
      lines.push(`[${idx + 1}] ${formatEventType(event.event_type)}`)
      lines.push(`    时间: ${new Date(event.timestamp).toLocaleTimeString('zh-CN')}`)
      if (event.duration_ms) {
        lines.push(`    耗时: ${event.duration_ms}ms`)
      }
      
      // 格式化事件数据
      if (event.data && Object.keys(event.data).length > 0) {
        lines.push('    数据:')
        for (const [key, value] of Object.entries(event.data)) {
          const valueStr = typeof value === 'string' 
            ? value 
            : JSON.stringify(value, null, 2)
          // 处理多行值
          const valueLines = valueStr.split('\n')
          if (valueLines.length === 1) {
            lines.push(`      ${key}: ${valueStr}`)
          } else {
            lines.push(`      ${key}:`)
            valueLines.forEach(line => lines.push(`        ${line}`))
          }
        }
      }
    })
  } else {
    lines.push('  (无事件记录)')
  }
  
  lines.push('')
  lines.push('=' .repeat(60))
  lines.push(`生成时间: ${new Date().toLocaleString('zh-CN')}`)
  
  return lines.join('\n')
}

// 复制日志到剪贴板
async function copyTraceToClipboard() {
  const text = formatTraceForCopy()
  
  try {
    await navigator.clipboard.writeText(text)
    copySuccess.value = true
    setTimeout(() => {
      copySuccess.value = false
    }, 2000)
  } catch (e) {
    console.error('[AgentView] Failed to copy:', e)
    // 后备方案：使用 textarea
    const textarea = document.createElement('textarea')
    textarea.value = text
    document.body.appendChild(textarea)
    textarea.select()
    document.execCommand('copy')
    document.body.removeChild(textarea)
    copySuccess.value = true
    setTimeout(() => {
      copySuccess.value = false
    }, 2000)
  }
}

// 格式化事件类型
function formatEventType(eventType: string): string {
  const typeMap: Record<string, string> = {
    'UserInput': '📝 用户输入',
    'IntentClassified': '🎯 意图识别',
    'FsmTransition': '🔀 状态转换',
    'ClarificationSent': '❓ 请求澄清',
    'UserClarified': '✅ 用户澄清',
    'PlanGenerated': '📋 生成计划',
    'EffectExecuted': '⚡ 执行 Effect',
    'EffectRolledBack': '↩️ 回滚 Effect',
    'ResponseSent': '📤 发送响应',
    'Error': '❌ 错误',
  }
  
  if (eventType.startsWith('Custom(')) {
    const customType = eventType.slice(8, -2)
    return `🔧 ${customType}`
  }
  
  return typeMap[eventType] || eventType
}

// 格式化时间戳
function formatTimestamp(ts: number): string {
  return new Date(ts).toLocaleTimeString('zh-CN', {
    hour: '2-digit',
    minute: '2-digit',
    second: '2-digit',
  })
}
</script>

<template>
  <div class="agent-view h-full flex flex-col">
      <!-- 页面标题 -->
      <header class="flex items-center justify-between px-6 py-4 border-b border-dark-800">
        <div>
          <h1 class="text-xl font-semibold text-dark-100">Agent</h1>
          <p class="text-sm text-dark-500 mt-1">
            与 AI 助手对话，让它帮你完成任务
          </p>
        </div>
        <div class="flex items-center gap-3">
          <span 
            class="flex items-center gap-1.5 text-xs"
            :class="llmStore.isBailianAvailable ? 'text-security-public' : 'text-dark-500'"
          >
            <span class="w-2 h-2 rounded-full" 
                  :class="llmStore.isBailianAvailable ? 'bg-security-public' : 'bg-dark-600'" />
            百炼
          </span>
          <span 
            class="flex items-center gap-1.5 text-xs"
            :class="llmStore.isLocalAvailable ? 'text-security-public' : 'text-dark-500'"
          >
            <span class="w-2 h-2 rounded-full" 
                  :class="llmStore.isLocalAvailable ? 'bg-security-public' : 'bg-dark-600'" />
            本地
          </span>
          <button 
            v-if="messages.length > 0"
            class="btn-ghost text-sm"
            @click="clearChat"
          >
            清空对话
          </button>
          
          <!-- 日志按钮 -->
          <button 
            v-if="messages.length > 0"
            class="flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-sm transition-colors"
            :class="showTraceModal 
              ? 'bg-brand-500/20 text-brand-400' 
              : 'text-dark-400 hover:bg-dark-800 hover:text-dark-200'"
            @click="openTraceModal"
          >
            <svg class="w-4 h-4" fill="none" viewBox="0 0 24 24" stroke="currentColor">
              <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" 
                d="M9 5H7a2 2 0 00-2 2v12a2 2 0 002 2h10a2 2 0 002-2V7a2 2 0 00-2-2h-2M9 5a2 2 0 002 2h2a2 2 0 002-2M9 5a2 2 0 012-2h2a2 2 0 012 2m-3 7h3m-3 4h3m-6-4h.01M9 16h.01" />
            </svg>
            执行日志
          </button>
        </div>
      </header>

      <!-- 聊天区域 -->
      <div 
        ref="chatContainer"
        class="flex-1 overflow-auto p-6"
      >
        <!-- 空状态 -->
        <div v-if="messages.length === 0" class="h-full flex items-center justify-center">
          <div class="text-center max-w-md">
            <div class="w-20 h-20 mx-auto mb-6 rounded-2xl bg-gradient-to-br from-brand-500 to-brand-700 
                        flex items-center justify-center">
              <svg class="w-10 h-10 text-white" fill="none" viewBox="0 0 24 24" stroke="currentColor">
                <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" 
                      d="M9.75 17L9 20l-1 1h8l-1-1-.75-3M3 13h18M5 17h14a2 2 0 002-2V5a2 2 0 00-2-2H5a2 2 0 00-2 2v10a2 2 0 002 2z" />
              </svg>
            </div>
            <h2 class="text-xl font-semibold text-dark-200 mb-2">开始与 Agent 对话</h2>
            <p class="text-dark-500 mb-6">
              我可以帮你整理记录、生成摘要、回答问题，或执行一些简单任务。
            </p>
            <div class="flex flex-wrap gap-2 justify-center">
              <button 
                class="px-4 py-2 bg-dark-800 text-dark-300 rounded-lg text-sm hover:bg-dark-700"
                @click="inputMessage = '帮我总结今天的记录'"
              >
                总结今天的记录
              </button>
              <button 
                class="px-4 py-2 bg-dark-800 text-dark-300 rounded-lg text-sm hover:bg-dark-700"
                @click="inputMessage = '我最近在关注什么话题？'"
              >
                分析我的关注点
              </button>
              <button 
                class="px-4 py-2 bg-dark-800 text-dark-300 rounded-lg text-sm hover:bg-dark-700"
                @click="inputMessage = '帮我整理待办任务'"
              >
                整理待办任务
              </button>
            </div>
          </div>
        </div>

        <!-- 消息列表 -->
        <div v-else class="space-y-4 max-w-3xl mx-auto">
          <div
            v-for="message in messages"
            :key="message.id"
            class="flex"
            :class="message.role === 'user' ? 'justify-end' : 'justify-start'"
          >
            <div 
              class="max-w-[80%] rounded-2xl px-4 py-3"
              :class="message.role === 'user' 
                ? 'bg-brand-600 text-white rounded-br-md' 
                : 'bg-dark-800 text-dark-200 rounded-bl-md'"
            >
              <p class="whitespace-pre-wrap">{{ message.content }}</p>
              
              <!-- 建议按钮 -->
              <div v-if="message.suggestions?.length" class="flex flex-wrap gap-2 mt-3 pt-3 border-t border-dark-700/50">
                <button
                  v-for="suggestion in message.suggestions"
                  :key="suggestion"
                  class="suggestion-btn px-3 py-1.5 text-sm rounded-lg transition-all"
                  :class="suggestionHasForm(suggestion) 
                    ? 'bg-brand-600/20 text-brand-300 border border-brand-500/30 hover:bg-brand-600/30' 
                    : 'bg-dark-700/50 text-dark-300 hover:bg-dark-600'"
                  @click="handleSuggestionClick(suggestion)"
                >
                  <span v-if="suggestionHasForm(suggestion)" class="mr-1">📝</span>
                  {{ suggestion }}
                </button>
              </div>
              
              <!-- 分页提示 -->
              <div v-if="message.listMeta?.has_more" class="mt-2 text-xs text-dark-500">
                第 {{ message.listMeta.current_page }}/{{ message.listMeta.total_pages }} 页
                • 输入数字选择项目，输入"更多"查看下一页
              </div>
              
              <div 
                class="flex items-center gap-2 mt-2 text-xs"
                :class="message.role === 'user' ? 'text-brand-200' : 'text-dark-500'"
              >
                <span>{{ formatTime(message.timestamp) }}</span>
                <span v-if="message.model">• {{ message.model }}</span>
                <span v-if="message.tokensUsed">• {{ message.tokensUsed }} tokens</span>
              </div>
            </div>
          </div>

          <!-- 正在输入 -->
          <div v-if="loading" class="flex justify-start">
            <div class="bg-dark-800 text-dark-200 rounded-2xl rounded-bl-md px-4 py-3">
              <div class="flex items-center gap-2">
                <LoadingSpinner size="sm" />
                <span class="text-dark-400">正在思考...</span>
              </div>
            </div>
          </div>
        </div>
      </div>
      
      <!-- 动态表单 Modal -->
      <DynamicFormModal
        :visible="showFormModal"
        :schema="currentFormSchema"
        @close="closeFormModal"
        @submit="handleFormSubmit"
      />

      <!-- 输入区域 -->
      <div class="border-t border-dark-800 p-4">
        <div class="max-w-3xl mx-auto">
          <div class="flex items-end gap-3">
            <div class="flex-1 relative">
              <textarea
                v-model="inputMessage"
                class="input-base resize-none pr-12"
                :rows="1"
                placeholder="输入消息..."
                :disabled="loading"
                @keydown="handleKeydown"
              />
              <button
                class="absolute right-2 bottom-2 p-2 rounded-lg transition-colors"
                :class="inputMessage.trim() && !loading 
                  ? 'text-brand-500 hover:bg-brand-500/10' 
                  : 'text-dark-600'"
                :disabled="!inputMessage.trim() || loading"
                @click="sendMessage"
              >
                <svg class="w-5 h-5" fill="none" viewBox="0 0 24 24" stroke="currentColor">
                  <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" 
                        d="M12 19l9 2-9-18-9 18 9-2zm0 0v-8" />
                </svg>
              </button>
            </div>
          </div>
          <p class="text-xs text-dark-600 mt-2 text-center">
            按 Enter 发送，Shift+Enter 换行。安全等级 L2/L3 的内容不会发送到云端。
          </p>
        </div>
      </div>
      
      <!-- 日志弹窗 -->
      <Teleport to="body">
        <Transition name="modal">
          <div 
            v-if="showTraceModal"
            class="fixed inset-0 z-50 flex items-center justify-center p-4"
          >
            <!-- 遮罩 -->
            <div 
              class="absolute inset-0 bg-black/60 backdrop-blur-sm"
              @click="closeTraceModal"
            />
            
            <!-- 弹窗内容 -->
            <div class="relative w-full max-w-2xl max-h-[80vh] bg-dark-900 rounded-2xl shadow-2xl border border-dark-700 flex flex-col overflow-hidden">
              <!-- 弹窗头部 -->
              <div class="flex-shrink-0 px-6 py-4 border-b border-dark-700 flex items-center justify-between">
                <div class="flex items-center gap-3">
                  <div class="w-10 h-10 rounded-xl bg-gradient-to-br from-brand-500/20 to-purple-600/20 flex items-center justify-center">
                    <svg class="w-5 h-5 text-brand-400" fill="none" viewBox="0 0 24 24" stroke="currentColor">
                      <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" 
                        d="M9 5H7a2 2 0 00-2 2v12a2 2 0 002 2h10a2 2 0 002-2V7a2 2 0 00-2-2h-2M9 5a2 2 0 002 2h2a2 2 0 002-2M9 5a2 2 0 012-2h2a2 2 0 012 2" />
                    </svg>
                  </div>
                  <div>
                    <h3 class="text-lg font-semibold text-dark-100">执行日志链</h3>
                    <p class="text-xs text-dark-500">查看当前回复的完整执行过程</p>
                  </div>
                </div>
                
                <div class="flex items-center gap-2">
                  <!-- 刷新按钮 -->
                  <button 
                    class="p-2 rounded-lg text-dark-400 hover:bg-dark-800 hover:text-dark-200 transition-colors"
                    :disabled="isLoadingTrace"
                    @click="fetchLatestTrace"
                  >
                    <svg class="w-5 h-5" :class="{ 'animate-spin': isLoadingTrace }" fill="none" viewBox="0 0 24 24" stroke="currentColor">
                      <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" 
                        d="M4 4v5h.582m15.356 2A8.001 8.001 0 004.582 9m0 0H9m11 11v-5h-.581m0 0a8.003 8.003 0 01-15.357-2m15.357 2H15" />
                    </svg>
                  </button>
                  
                  <!-- 复制按钮 -->
                  <button 
                    class="flex items-center gap-1.5 px-3 py-2 rounded-lg transition-colors"
                    :class="copySuccess 
                      ? 'bg-green-500/20 text-green-400' 
                      : 'bg-dark-800 text-dark-300 hover:bg-dark-700'"
                    :disabled="!currentTraceData"
                    @click="copyTraceToClipboard"
                  >
                    <svg v-if="copySuccess" class="w-4 h-4" fill="none" viewBox="0 0 24 24" stroke="currentColor">
                      <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M5 13l4 4L19 7" />
                    </svg>
                    <svg v-else class="w-4 h-4" fill="none" viewBox="0 0 24 24" stroke="currentColor">
                      <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" 
                        d="M8 16H6a2 2 0 01-2-2V6a2 2 0 012-2h8a2 2 0 012 2v2m-6 12h8a2 2 0 002-2v-8a2 2 0 00-2-2h-8a2 2 0 00-2 2v8a2 2 0 002 2z" />
                    </svg>
                    <span class="text-sm">{{ copySuccess ? '已复制' : '复制日志' }}</span>
                  </button>
                  
                  <!-- 关闭按钮 -->
                  <button 
                    class="p-2 rounded-lg text-dark-400 hover:bg-dark-800 hover:text-dark-200 transition-colors"
                    @click="closeTraceModal"
                  >
                    <svg class="w-5 h-5" fill="none" viewBox="0 0 24 24" stroke="currentColor">
                      <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M6 18L18 6M6 6l12 12" />
                    </svg>
                  </button>
                </div>
              </div>
              
              <!-- 弹窗内容 -->
              <div class="flex-1 overflow-y-auto p-6">
                <!-- 加载中 -->
                <div v-if="isLoadingTrace" class="flex items-center justify-center py-12">
                  <div class="flex items-center gap-3 text-dark-400">
                    <svg class="w-6 h-6 animate-spin" fill="none" viewBox="0 0 24 24">
                      <circle class="opacity-25" cx="12" cy="12" r="10" stroke="currentColor" stroke-width="4"></circle>
                      <path class="opacity-75" fill="currentColor" d="M4 12a8 8 0 018-8V0C5.373 0 0 5.373 0 12h4zm2 5.291A7.962 7.962 0 014 12H0c0 3.042 1.135 5.824 3 7.938l3-2.647z"></path>
                    </svg>
                    <span>加载日志中...</span>
                  </div>
                </div>
                
                <!-- 无数据 -->
                <div v-else-if="!currentTraceData" class="text-center py-12">
                  <svg class="w-16 h-16 mx-auto mb-4 text-dark-600" fill="none" viewBox="0 0 24 24" stroke="currentColor">
                    <path stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" 
                      d="M9 5H7a2 2 0 00-2 2v12a2 2 0 002 2h10a2 2 0 002-2V7a2 2 0 00-2-2h-2M9 5a2 2 0 002 2h2a2 2 0 002-2M9 5a2 2 0 012-2h2a2 2 0 012 2" />
                  </svg>
                  <p class="text-dark-400">暂无日志记录</p>
                  <p class="text-sm text-dark-500 mt-1">发送消息后将显示执行日志</p>
                </div>
                
                <!-- 日志内容 -->
                <div v-else class="space-y-6">
                  <!-- 基本信息 -->
                  <div class="grid grid-cols-2 gap-4 p-4 bg-dark-800/50 rounded-xl">
                    <div>
                      <span class="text-xs text-dark-500">会话 ID</span>
                      <p class="text-sm text-dark-300 font-mono truncate">{{ currentTraceData.session_id }}</p>
                    </div>
                    <div>
                      <span class="text-xs text-dark-500">追踪 ID</span>
                      <p class="text-sm text-dark-300 font-mono truncate">{{ currentTraceData.trace_id }}</p>
                    </div>
                    <div>
                      <span class="text-xs text-dark-500">开始时间</span>
                      <p class="text-sm text-dark-300">{{ new Date(currentTraceData.start_time).toLocaleString('zh-CN') }}</p>
                    </div>
                    <div>
                      <span class="text-xs text-dark-500">执行耗时</span>
                      <p class="text-sm" :class="currentTraceData.end_time ? 'text-green-400' : 'text-yellow-400'">
                        {{ currentTraceData.end_time ? `${currentTraceData.duration_ms}ms` : '进行中...' }}
                      </p>
                    </div>
                  </div>
                  
                  <!-- 事件链 -->
                  <div>
                    <h4 class="text-sm font-medium text-dark-300 mb-3 flex items-center gap-2">
                      <svg class="w-4 h-4" fill="none" viewBox="0 0 24 24" stroke="currentColor">
                        <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" 
                          d="M13 10V3L4 14h7v7l9-11h-7z" />
                      </svg>
                      事件链条 ({{ currentTraceData.events?.length || 0 }} 个事件)
                    </h4>
                    
                    <div class="space-y-3">
                      <div 
                        v-for="(event, idx) in currentTraceData.events" 
                        :key="event.event_id"
                        class="relative pl-6 pb-4"
                      >
                        <!-- 时间线 -->
                        <div class="absolute left-0 top-0 bottom-0 flex flex-col items-center">
                          <div 
                            class="w-3 h-3 rounded-full border-2 bg-dark-900"
                            :class="{
                              'border-brand-500': event.event_type.includes('Input'),
                              'border-purple-500': event.event_type.includes('Intent') || event.event_type.includes('Classified'),
                              'border-green-500': event.event_type.includes('Executed') || event.event_type.includes('Response'),
                              'border-red-500': event.event_type.includes('Error'),
                              'border-yellow-500': event.event_type.includes('Clarif'),
                              'border-dark-500': !['Input', 'Intent', 'Classified', 'Executed', 'Response', 'Error', 'Clarif'].some(t => event.event_type.includes(t)),
                            }"
                          />
                          <div 
                            v-if="idx < currentTraceData.events.length - 1"
                            class="flex-1 w-0.5 bg-dark-700 mt-1"
                          />
                        </div>
                        
                        <!-- 事件内容 -->
                        <div class="bg-dark-800/50 rounded-lg p-3 ml-2">
                          <div class="flex items-center justify-between mb-2">
                            <span class="font-medium text-dark-200">{{ formatEventType(event.event_type) }}</span>
                            <div class="flex items-center gap-2 text-xs text-dark-500">
                              <span v-if="event.duration_ms" class="px-1.5 py-0.5 rounded bg-dark-700">{{ event.duration_ms }}ms</span>
                              <span>{{ formatTimestamp(event.timestamp) }}</span>
                            </div>
                          </div>
                          
                          <!-- 事件数据 -->
                          <div v-if="event.data && Object.keys(event.data).length > 0" class="space-y-1 text-sm">
                            <div 
                              v-for="(value, key) in event.data" 
                              :key="key"
                              class="flex gap-2"
                            >
                              <span class="text-dark-500 flex-shrink-0">{{ key }}:</span>
                              <span class="text-dark-300 break-all">
                                {{ typeof value === 'string' ? value : JSON.stringify(value) }}
                              </span>
                            </div>
                          </div>
                        </div>
                      </div>
                    </div>
                  </div>
                </div>
              </div>
              
              <!-- 弹窗底部 -->
              <div class="flex-shrink-0 px-6 py-3 border-t border-dark-700 bg-dark-800/50">
                <p class="text-xs text-dark-500 text-center">
                  💡 点击「复制日志」可以将完整日志复制到剪贴板，方便分享排查问题
                </p>
              </div>
            </div>
          </div>
        </Transition>
      </Teleport>
  </div>
</template>

<style scoped>
/* 弹窗动画 */
.modal-enter-active,
.modal-leave-active {
  transition: all 0.3s ease;
}

.modal-enter-from,
.modal-leave-to {
  opacity: 0;
}

.modal-enter-from .relative,
.modal-leave-to .relative {
  transform: scale(0.95) translateY(10px);
}
</style>


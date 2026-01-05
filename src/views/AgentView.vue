<script setup lang="ts">
import { ref, computed, nextTick, onMounted, watch } from 'vue'
import { useLLMStore } from '@/stores/llm'
import { LoadingSpinner, DynamicFormModal } from '@/components/common'
import type { FormSchema } from '@/types/skill'
import type { FormSubmitResult } from '@/components/common/DynamicFormModal.vue'

const llmStore = useLLMStore()

const inputMessage = ref('')
const chatContainer = ref<HTMLElement | null>(null)
const messages = computed(() => llmStore.messages)
const loading = computed(() => llmStore.loading)

// 动态表单状态
const showFormModal = ref(false)
const currentFormSchema = ref<FormSchema | null>(null)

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
  </div>
</template>


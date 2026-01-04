<script setup lang="ts">
import { ref, onMounted, nextTick, watch } from 'vue'
import { invoke } from '@/api/bridge'
import { useRouter } from 'vue-router'

const router = useRouter()

const inputRef = ref<HTMLInputElement | null>(null)
const inputContent = ref('')
const isProcessing = ref(false)
const result = ref<{
  success: boolean
  message: string
  data?: any
  suggestions?: string[]
} | null>(null)
const showResult = ref(false)

// 监听全局聚焦事件
onMounted(() => {
  // Tauri 事件监听
  if ((window as any).__TAURI__) {
    import('@tauri-apps/api/event').then(({ listen }) => {
      listen('ai-command-focus', () => {
        focusInput()
      })
    })
  }
  
  // 初始聚焦
  focusInput()
})

function focusInput() {
  nextTick(() => {
    inputRef.value?.focus()
  })
}

// ESC 关闭
function handleKeydown(event: KeyboardEvent) {
  if (event.key === 'Escape') {
    hideWindow()
  } else if (event.key === 'Enter' && !event.shiftKey) {
    event.preventDefault()
    handleSubmit()
  }
}

async function hideWindow() {
  try {
    await invoke('hide_ai_command')
  } catch (e) {
    console.error('Failed to hide window:', e)
  }
}

async function handleSubmit() {
  const content = inputContent.value.trim()
  if (!content || isProcessing.value) return

  isProcessing.value = true
  result.value = null
  showResult.value = false

  try {
    // 解析意图
    const intentResult = await invoke<{
      intent: any
      confidence: number
      raw_input: string
      suggested_response?: string
    }>('parse_intent', { input: content, useLlm: true })

    // 执行意图
    const execResult = await invoke<{
      success: boolean
      message: string
      data?: any
      suggestions?: string[]
    }>('execute_intent', { intentResult })

    result.value = execResult
    showResult.value = true

    // 处理特殊动作
    if (execResult.data?.action) {
      handleAction(execResult.data.action, execResult.data)
    }

    // 如果成功，清空输入
    if (execResult.success && !execResult.data?.action) {
      setTimeout(() => {
        inputContent.value = ''
        showResult.value = false
      }, 1500)
    }
  } catch (e) {
    console.error('Intent processing failed:', e)
    result.value = {
      success: false,
      message: `处理失败: ${e}`,
    }
    showResult.value = true
  } finally {
    isProcessing.value = false
  }
}

function handleAction(action: string, data: any) {
  switch (action) {
    case 'navigate':
      router.push(data.target)
      hideWindow()
      break
    case 'hide_ai_command':
      hideWindow()
      break
    case 'show_main':
      // 主窗口显示由 Tauri 处理
      hideWindow()
      break
  }
}

function handleSuggestionClick(suggestion: string) {
  inputContent.value = suggestion
  focusInput()
}

// 监听输入变化重置结果
watch(inputContent, () => {
  if (showResult.value) {
    showResult.value = false
  }
})
</script>

<template>
  <div 
    class="ai-command-container w-full h-full flex flex-col"
    @keydown="handleKeydown"
  >
    <!-- 主输入区域 -->
    <div class="ai-command-input-wrapper glass-dark rounded-2xl overflow-hidden shadow-2xl border border-dark-700/50">
      <!-- 拖动区域 -->
      <div class="drag-region" data-tauri-drag-region></div>
      
      <!-- 输入行 -->
      <div class="flex items-center px-4 py-3 gap-3">
        <!-- AI 图标（可拖动区域） -->
        <div class="flex-shrink-0 drag-handle" data-tauri-drag-region>
          <div 
            class="w-8 h-8 rounded-full bg-gradient-to-br from-brand-500 to-purple-600 flex items-center justify-center cursor-move"
            :class="{ 'animate-pulse': isProcessing }"
          >
            <svg class="w-4 h-4 text-white" fill="none" viewBox="0 0 24 24" stroke="currentColor">
              <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" 
                d="M9.663 17h4.673M12 3v1m6.364 1.636l-.707.707M21 12h-1M4 12H3m3.343-5.657l-.707-.707m2.828 9.9a5 5 0 117.072 0l-.548.547A3.374 3.374 0 0014 18.469V19a2 2 0 11-4 0v-.531c0-.895-.356-1.754-.988-2.386l-.548-.547z" />
            </svg>
          </div>
        </div>
        
        <!-- 输入框（不可拖动） -->
        <input
          ref="inputRef"
          v-model="inputContent"
          type="text"
          class="flex-1 bg-transparent text-dark-100 text-base placeholder-dark-500 outline-none no-drag"
          placeholder="输入任何想法、问题或命令..."
          :disabled="isProcessing"
          @keydown.enter.prevent="handleSubmit"
        />
        
        <!-- 状态指示 / 提交按钮（不可拖动） -->
        <div class="flex-shrink-0 flex items-center gap-2 no-drag">
          <span v-if="isProcessing" class="text-xs text-dark-500">处理中...</span>
          <kbd v-else class="px-2 py-1 text-xs bg-dark-700/50 rounded text-dark-400">
            Enter
          </kbd>
        </div>
      </div>
      
      <!-- 结果展示区域 -->
      <Transition name="result">
        <div 
          v-if="showResult && result" 
          class="border-t border-dark-700/50 px-4 py-3"
        >
          <div 
            class="flex items-start gap-3"
            :class="result.success ? 'text-dark-200' : 'text-red-400'"
          >
            <!-- 状态图标 -->
            <div class="flex-shrink-0 mt-0.5">
              <svg v-if="result.success" class="w-5 h-5 text-green-500" fill="none" viewBox="0 0 24 24" stroke="currentColor">
                <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M5 13l4 4L19 7" />
              </svg>
              <svg v-else class="w-5 h-5 text-red-500" fill="none" viewBox="0 0 24 24" stroke="currentColor">
                <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M6 18L18 6M6 6l12 12" />
              </svg>
            </div>
            
            <!-- 消息 -->
            <div class="flex-1 min-w-0">
              <p class="text-sm whitespace-pre-wrap">{{ result.message }}</p>
              
              <!-- 建议 -->
              <div v-if="result.suggestions?.length" class="mt-2 flex flex-wrap gap-2 no-drag">
                <button
                  v-for="(suggestion, idx) in result.suggestions"
                  :key="idx"
                  class="suggestion-btn px-2 py-1 text-xs bg-dark-700/50 hover:bg-dark-600 rounded text-dark-300 transition-colors"
                  @click="handleSuggestionClick(suggestion)"
                >
                  {{ suggestion }}
                </button>
              </div>
            </div>
          </div>
        </div>
      </Transition>
    </div>
    
    <!-- 快捷提示 -->
    <div class="mt-2 flex items-center justify-center gap-4 text-xs text-dark-500/70">
      <span>ESC 关闭</span>
      <span>?搜索</span>
      <span>/命令</span>
      <span>帮助</span>
    </div>
  </div>
</template>

<style scoped>
.ai-command-container {
  padding: 8px;
}

.glass-dark {
  background: rgba(23, 23, 23, 0.95);
  backdrop-filter: blur(20px);
}

/* 拖动区域 - 顶部边缘 */
.drag-region {
  height: 8px;
  -webkit-app-region: drag;
  cursor: move;
}

/* 可拖动的把手 */
.drag-handle {
  -webkit-app-region: drag;
}

/* 不可拖动的元素 */
.no-drag {
  -webkit-app-region: no-drag;
}

/* 建议按钮不可拖动 */
:deep(.suggestion-btn) {
  -webkit-app-region: no-drag;
}

.result-enter-active,
.result-leave-active {
  transition: all 0.2s ease;
}

.result-enter-from,
.result-leave-to {
  opacity: 0;
  transform: translateY(-10px);
}
</style>


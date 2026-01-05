<script setup lang="ts">
import { ref, onMounted, nextTick, watch } from 'vue'
import { invoke, getWindow, isInTauri } from '@/api/bridge'
import { useRouter } from 'vue-router'
import { useFsm } from '@/composables/useFsm'
import { ClarificationDialog, ConfirmationDialog } from '@/components/fsm'
import type { ClarificationInfo, ConfirmationInfo } from '@/types'

const router = useRouter()
const isExpanded = ref(false)

// FSM 组合函数
const fsm = useFsm()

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

// FSM 对话框状态（从 fsm 组合函数获取）
const pendingClarification = ref<ClarificationInfo | null>(null)
const pendingConfirmation = ref<ConfirmationInfo | null>(null)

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
    // 如果有对话框显示，先关闭对话框
    if (fsm.showClarification.value || fsm.showConfirmation.value) {
      fsm.cancelClarification()
      fsm.cancelConfirmation()
    } else {
      hideWindow()
    }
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

// 窗口控制函数
async function closeWindow() {
  await hideWindow()
}

// 手动拖动窗口
async function startDrag() {
  if (!isInTauri()) return
  try {
    const win = await getWindow()
    await win.startDragging()
  } catch (e) {
    console.error('Failed to start dragging:', e)
  }
}

async function toggleExpand() {
  try {
    const win = await getWindow()
    if (isExpanded.value) {
      // 收缩回默认高度
      await win.setSize({ type: 'Logical', width: 680, height: 80 })
      isExpanded.value = false
    } else {
      // 展开窗口高度
      await win.setSize({ type: 'Logical', width: 680, height: 400 })
      isExpanded.value = true
    }
  } catch (e) {
    console.error('Failed to resize window:', e)
  }
}

async function resetWindowSize() {
  try {
    const win = await getWindow()
    await win.setSize({ type: 'Logical', width: 680, height: 80 })
    isExpanded.value = false
  } catch (e) {
    console.error('Failed to reset window size:', e)
  }
}

async function handleSubmit() {
  const content = inputContent.value.trim()
  if (!content || isProcessing.value) return

  isProcessing.value = true
  result.value = null
  showResult.value = false

  try {
    // 使用 FSM 处理用户输入
    const fsmResult = await fsm.processInput(content)

    // 显示结果
    result.value = {
      success: fsmResult.success,
      message: fsmResult.message,
    }
    showResult.value = true

    // 更新 FSM 对话框状态
    if (fsmResult.needsClarification) {
      pendingClarification.value = fsm.pendingClarification.value
    }
    if (fsmResult.needsConfirmation) {
      pendingConfirmation.value = fsm.pendingConfirmation.value
    }

    // 处理特殊动作
    if (fsmResult.result?.result?.data) {
      const data = fsmResult.result.result.data as { action?: string; target?: string }
      if (data.action) {
        handleAction(data.action, data)
      }
    }

    // 如果成功且不需要更多交互，清空输入
    if (fsmResult.success && !fsmResult.needsClarification && !fsmResult.needsConfirmation) {
      setTimeout(() => {
        inputContent.value = ''
        showResult.value = false
      }, 1500)
    }
  } catch (e) {
    console.error('FSM processing failed:', e)
    result.value = {
      success: false,
      message: `处理失败: ${e}`,
    }
    showResult.value = true
  } finally {
    isProcessing.value = false
  }
}

// 处理澄清对话框提交
async function handleClarificationSubmit(response: { selectedOption?: number; text?: string }) {
  isProcessing.value = true
  
  try {
    const clarificationId = `clarify_${Date.now()}`
    const text = response.text || (
      response.selectedOption !== undefined && fsm.pendingClarification.value
        ? fsm.pendingClarification.value.options[response.selectedOption]
        : ''
    )
    
    const clarifyResult = await fsm.submitClarification(
      clarificationId,
      text,
      response.selectedOption
    )

    if (clarifyResult.success) {
      result.value = {
        success: true,
        message: clarifyResult.resolvedIntent
          ? `已理解为: ${clarifyResult.resolvedIntent.domain} - ${clarifyResult.resolvedIntent.action}`
          : '已更新',
      }
      showResult.value = true
      
      // 如果已解析意图，自动执行
      if (clarifyResult.resolvedIntent) {
        const execResult = await fsm.executeIntent(clarifyResult.resolvedIntent)
        if (execResult.success && execResult.result) {
          result.value = {
            success: true,
            message: execResult.result.message,
          }
        }
        
        // 清空输入
        setTimeout(() => {
          inputContent.value = ''
          showResult.value = false
        }, 1500)
      }
    } else {
      result.value = {
        success: false,
        message: clarifyResult.error || '澄清失败',
      }
      showResult.value = true
    }
  } catch (e) {
    result.value = {
      success: false,
      message: `澄清失败: ${e}`,
    }
    showResult.value = true
  } finally {
    isProcessing.value = false
    pendingClarification.value = null
  }
}

// 处理确认对话框
async function handleConfirmation() {
  isProcessing.value = true
  
  try {
    const execResult = await fsm.confirmExecution()
    
    if (execResult?.success) {
      result.value = {
        success: true,
        message: execResult.result?.message || '操作已执行',
      }
    } else {
      result.value = {
        success: false,
        message: execResult?.error || '执行失败',
      }
    }
    showResult.value = true
    
    // 清空输入
    setTimeout(() => {
      inputContent.value = ''
      showResult.value = false
    }, 1500)
  } catch (e) {
    result.value = {
      success: false,
      message: `执行失败: ${e}`,
    }
    showResult.value = true
  } finally {
    isProcessing.value = false
    pendingConfirmation.value = null
  }
}

// 取消确认
function handleCancelConfirmation() {
  fsm.cancelConfirmation()
  pendingConfirmation.value = null
  result.value = {
    success: true,
    message: '已取消',
  }
  showResult.value = true
}

// 取消澄清
function handleCancelClarification() {
  fsm.cancelClarification()
  pendingClarification.value = null
  result.value = {
    success: true,
    message: '已取消',
  }
  showResult.value = true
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
      <!-- 标题栏 - 拖动区域 + 窗口控制按钮 -->
      <div 
        class="titlebar flex items-center justify-between h-7 px-2 bg-dark-800/50 cursor-move"
        @mousedown="startDrag"
      >
        <!-- 左侧拖动指示 -->
        <div class="flex items-center gap-1.5 text-dark-500 pointer-events-none select-none">
          <svg class="w-3 h-3" fill="currentColor" viewBox="0 0 24 24">
            <circle cx="4" cy="6" r="2"/>
            <circle cx="12" cy="6" r="2"/>
            <circle cx="4" cy="12" r="2"/>
            <circle cx="12" cy="12" r="2"/>
            <circle cx="4" cy="18" r="2"/>
            <circle cx="12" cy="18" r="2"/>
          </svg>
          <span class="text-xs">AI OS</span>
        </div>
        
        <!-- 右侧窗口控制按钮 -->
        <div class="flex items-center gap-0.5" @mousedown.stop>
          <!-- 展开/收缩 -->
          <button 
            class="window-btn p-1.5 rounded hover:bg-dark-600/50 transition-colors"
            :title="isExpanded ? '收缩窗口' : '展开窗口'"
            @click="toggleExpand"
          >
            <svg v-if="!isExpanded" class="w-3 h-3 text-dark-400" fill="none" viewBox="0 0 24 24" stroke="currentColor">
              <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M4 8V4m0 0h4M4 4l5 5m11-1V4m0 0h-4m4 0l-5 5M4 16v4m0 0h4m-4 0l5-5m11 5l-5-5m5 5v-4m0 4h-4" />
            </svg>
            <svg v-else class="w-3 h-3 text-dark-400" fill="none" viewBox="0 0 24 24" stroke="currentColor">
              <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M9 9V4.5M9 9H4.5M9 9L3.75 3.75M9 15v4.5M9 15H4.5M9 15l-5.25 5.25M15 9h4.5M15 9V4.5M15 9l5.25-5.25M15 15h4.5M15 15v4.5m0-4.5l5.25 5.25" />
            </svg>
          </button>
          
          <!-- 关闭按钮 -->
          <button 
            class="window-btn p-1.5 rounded hover:bg-red-500/30 transition-colors group"
            title="关闭 (ESC)"
            @click="closeWindow"
          >
            <svg class="w-3 h-3 text-dark-400 group-hover:text-red-400" fill="none" viewBox="0 0 24 24" stroke="currentColor">
              <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M6 18L18 6M6 6l12 12" />
            </svg>
          </button>
        </div>
      </div>
      
      <!-- 输入行 -->
      <div class="flex items-center px-4 py-3 gap-3">
        <!-- AI 图标 -->
        <div class="flex-shrink-0">
          <div 
            class="w-8 h-8 rounded-full bg-gradient-to-br from-brand-500 to-purple-600 flex items-center justify-center"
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
          <span v-else-if="fsm.activeFlow.value" class="text-xs text-brand-400">
            Flow: {{ fsm.activeFlow.value.currentStep }}/{{ fsm.activeFlow.value.totalSteps }}
          </span>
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
    
    <!-- FSM 澄清对话框 -->
    <ClarificationDialog
      v-if="fsm.pendingClarification.value"
      :clarification="fsm.pendingClarification.value"
      :visible="fsm.showClarification.value"
      @submit="handleClarificationSubmit"
      @cancel="handleCancelClarification"
    />
    
    <!-- FSM 确认对话框 -->
    <ConfirmationDialog
      v-if="fsm.pendingConfirmation.value"
      :confirmation="fsm.pendingConfirmation.value"
      :visible="fsm.showConfirmation.value"
      @confirm="handleConfirmation"
      @cancel="handleCancelConfirmation"
    />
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

/* 标题栏拖动区域 */
.titlebar {
  cursor: move;
}

/* 窗口控制按钮 */
.window-btn {
  cursor: pointer;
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

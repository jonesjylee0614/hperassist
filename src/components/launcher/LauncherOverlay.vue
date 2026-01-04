<script setup lang="ts">
import { ref, watch, nextTick } from 'vue'
import { useSettingsStore } from '@/stores/settings'
import { useEntryStore } from '@/stores/entry'
import { useLocalHotkey } from '@/composables/useHotkey'
import SecurityLevelSelector from './SecurityLevelSelector.vue'
import type { SecurityLevel, CreateEntryRequest } from '@/types'

const settingsStore = useSettingsStore()
const entryStore = useEntryStore()

const inputRef = ref<HTMLTextAreaElement | null>(null)
const inputContent = ref('')
const selectedSecurityLevel = ref<SecurityLevel>(1)
const isSubmitting = ref(false)
const showSuccess = ref(false)

// ESC 关闭
useLocalHotkey('Escape', () => {
  if (settingsStore.launcherVisible) {
    closeLauncher()
  }
})

// 监听可见性变化，聚焦输入框
watch(() => settingsStore.launcherVisible, async (visible) => {
  if (visible) {
    await nextTick()
    inputRef.value?.focus()
  }
})

function closeLauncher() {
  settingsStore.hideLauncher()
  inputContent.value = ''
  showSuccess.value = false
}

async function handleSubmit() {
  const content = inputContent.value.trim()
  if (!content || isSubmitting.value) return

  isSubmitting.value = true
  
  try {
    const request: CreateEntryRequest = {
      content,
      securityLevel: selectedSecurityLevel.value,
    }
    
    const entry = await entryStore.createEntry(request)
    
    if (entry) {
      showSuccess.value = true
      inputContent.value = ''
      
      // 短暂显示成功状态后关闭
      setTimeout(() => {
        closeLauncher()
      }, 500)
    }
  } catch (e) {
    console.error('Failed to create entry:', e)
  } finally {
    isSubmitting.value = false
  }
}

function handleKeydown(event: KeyboardEvent) {
  // Ctrl/Cmd + Enter 提交
  if ((event.ctrlKey || event.metaKey) && event.key === 'Enter') {
    event.preventDefault()
    handleSubmit()
  }
}

function handleBackdropClick(event: MouseEvent) {
  if (event.target === event.currentTarget) {
    closeLauncher()
  }
}
</script>

<template>
  <Transition name="launcher">
    <div
      v-if="settingsStore.launcherVisible"
      class="launcher-overlay fixed inset-0 z-50 flex items-start justify-center pt-[15vh]"
      @click="handleBackdropClick"
    >
      <!-- 背景遮罩 -->
      <div class="absolute inset-0 bg-dark-950/80 backdrop-blur-sm" />
      
      <!-- Launcher 主体 -->
      <div 
        class="launcher-container relative w-full max-w-2xl mx-4 animate-scale-in"
        @click.stop
      >
        <!-- 成功动画 -->
        <Transition name="success">
          <div 
            v-if="showSuccess"
            class="absolute inset-0 flex items-center justify-center bg-dark-800 rounded-2xl z-10"
          >
            <div class="flex items-center gap-3 text-security-public">
              <svg class="w-8 h-8" fill="none" viewBox="0 0 24 24" stroke="currentColor">
                <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M5 13l4 4L19 7" />
              </svg>
              <span class="text-lg font-medium">已记录</span>
            </div>
          </div>
        </Transition>

        <!-- 输入区域 -->
        <div class="glass rounded-2xl shadow-2xl shadow-dark-950/50 overflow-hidden">
          <!-- 输入框 -->
          <div class="relative">
            <textarea
              ref="inputRef"
              v-model="inputContent"
              class="w-full px-6 py-5 bg-transparent text-dark-100 text-lg placeholder-dark-500 
                     resize-none focus:outline-none"
              :rows="3"
              placeholder="记录一个想法、任务或感受..."
              :disabled="isSubmitting"
              @keydown="handleKeydown"
            />
          </div>

          <!-- 底部工具栏 -->
          <div class="flex items-center justify-between px-4 py-3 border-t border-dark-700/50 bg-dark-800/50">
            <!-- 安全等级选择 -->
            <SecurityLevelSelector v-model="selectedSecurityLevel" />
            
            <!-- 操作按钮 -->
            <div class="flex items-center gap-3">
              <span class="text-xs text-dark-500">
                Ctrl+Enter 提交
              </span>
              <button
                class="btn-primary px-4 py-1.5 text-sm"
                :disabled="!inputContent.trim() || isSubmitting"
                @click="handleSubmit"
              >
                <span v-if="isSubmitting" class="flex items-center gap-2">
                  <svg class="w-4 h-4 animate-spin" fill="none" viewBox="0 0 24 24">
                    <circle class="opacity-25" cx="12" cy="12" r="10" stroke="currentColor" stroke-width="4" />
                    <path class="opacity-75" fill="currentColor" d="M4 12a8 8 0 018-8V0C5.373 0 0 5.373 0 12h4zm2 5.291A7.962 7.962 0 014 12H0c0 3.042 1.135 5.824 3 7.938l3-2.647z" />
                  </svg>
                  记录中
                </span>
                <span v-else>记录</span>
              </button>
            </div>
          </div>
        </div>

        <!-- 快捷提示 -->
        <div class="mt-4 flex items-center justify-center gap-6 text-xs text-dark-500">
          <span class="flex items-center gap-1.5">
            <kbd class="px-1.5 py-0.5 bg-dark-800 rounded text-dark-400">ESC</kbd>
            关闭
          </span>
          <span class="flex items-center gap-1.5">
            <kbd class="px-1.5 py-0.5 bg-dark-800 rounded text-dark-400">Tab</kbd>
            切换安全等级
          </span>
        </div>
      </div>
    </div>
  </Transition>
</template>

<style scoped>
.launcher-enter-active,
.launcher-leave-active {
  transition: all 0.2s ease;
}

.launcher-enter-from,
.launcher-leave-to {
  opacity: 0;
}

.launcher-enter-from .launcher-container,
.launcher-leave-to .launcher-container {
  transform: scale(0.95) translateY(-10px);
  opacity: 0;
}

.success-enter-active,
.success-leave-active {
  transition: all 0.2s ease;
}

.success-enter-from,
.success-leave-to {
  opacity: 0;
  transform: scale(0.9);
}
</style>


<script setup lang="ts">
/**
 * 澄清对话框组件
 * 
 * 用于在用户意图不明确时显示澄清问题，让用户选择或输入更多信息
 */
import { ref, computed } from 'vue'
import type { ClarificationInfo } from '@/types'

const props = defineProps<{
  clarification: ClarificationInfo
  visible: boolean
}>()

const emit = defineEmits<{
  (e: 'submit', response: { selectedOption?: number; text?: string }): void
  (e: 'cancel'): void
}>()

const selectedOption = ref<number | undefined>(props.clarification.defaultOption)
const customText = ref('')

const hasOptions = computed(() => props.clarification.options.length > 0)

function handleOptionSelect(index: number) {
  selectedOption.value = index
}

function handleSubmit() {
  if (selectedOption.value !== undefined) {
    emit('submit', { selectedOption: selectedOption.value })
  } else if (customText.value.trim()) {
    emit('submit', { text: customText.value.trim() })
  }
}

function handleCancel() {
  emit('cancel')
}
</script>

<template>
  <Teleport to="body">
    <Transition name="fade">
      <div v-if="visible" class="clarification-overlay">
        <div class="clarification-dialog">
          <!-- 标题 -->
          <div class="dialog-header">
            <span class="dialog-icon">🤔</span>
            <span class="dialog-title">需要确认</span>
          </div>

          <!-- 问题 -->
          <div class="dialog-question">
            {{ clarification.question }}
          </div>

          <!-- 选项列表 -->
          <div v-if="hasOptions" class="dialog-options">
            <button
              v-for="(option, index) in clarification.options"
              :key="index"
              class="option-button"
              :class="{ selected: selectedOption === index }"
              @click="handleOptionSelect(index)"
            >
              <span class="option-index">{{ index + 1 }}</span>
              <span class="option-text">{{ option }}</span>
            </button>
          </div>

          <!-- 自定义输入 -->
          <div class="dialog-input">
            <input
              v-model="customText"
              type="text"
              placeholder="或者输入其他回复..."
              @keyup.enter="handleSubmit"
            />
          </div>

          <!-- 操作按钮 -->
          <div class="dialog-actions">
            <button class="btn-cancel" @click="handleCancel">
              取消
            </button>
            <button 
              class="btn-confirm" 
              :disabled="selectedOption === undefined && !customText.trim()"
              @click="handleSubmit"
            >
              确认
            </button>
          </div>
        </div>
      </div>
    </Transition>
  </Teleport>
</template>

<style scoped>
.clarification-overlay {
  position: fixed;
  inset: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  background: rgba(0, 0, 0, 0.5);
  backdrop-filter: blur(4px);
  z-index: 9999;
}

.clarification-dialog {
  width: 100%;
  max-width: 480px;
  background: var(--bg-card, #1e1e2e);
  border-radius: 16px;
  border: 1px solid var(--border-color, #313244);
  box-shadow: 0 20px 40px rgba(0, 0, 0, 0.4);
  overflow: hidden;
}

.dialog-header {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 16px 20px;
  border-bottom: 1px solid var(--border-color, #313244);
}

.dialog-icon {
  font-size: 24px;
}

.dialog-title {
  font-size: 16px;
  font-weight: 600;
  color: var(--text-primary, #cdd6f4);
}

.dialog-question {
  padding: 20px;
  font-size: 15px;
  line-height: 1.6;
  color: var(--text-primary, #cdd6f4);
}

.dialog-options {
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 0 20px;
}

.option-button {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 12px 16px;
  background: var(--bg-secondary, #181825);
  border: 1px solid var(--border-color, #313244);
  border-radius: 10px;
  cursor: pointer;
  transition: all 0.2s ease;
  text-align: left;
}

.option-button:hover {
  background: var(--bg-hover, #45475a);
  border-color: var(--accent-color, #89b4fa);
}

.option-button.selected {
  background: var(--accent-color-alpha, rgba(137, 180, 250, 0.15));
  border-color: var(--accent-color, #89b4fa);
}

.option-index {
  display: flex;
  align-items: center;
  justify-content: center;
  width: 24px;
  height: 24px;
  font-size: 12px;
  font-weight: 600;
  color: var(--accent-color, #89b4fa);
  background: var(--accent-color-alpha, rgba(137, 180, 250, 0.15));
  border-radius: 6px;
}

.option-text {
  flex: 1;
  font-size: 14px;
  color: var(--text-primary, #cdd6f4);
}

.dialog-input {
  padding: 16px 20px;
}

.dialog-input input {
  width: 100%;
  padding: 12px 16px;
  font-size: 14px;
  color: var(--text-primary, #cdd6f4);
  background: var(--bg-secondary, #181825);
  border: 1px solid var(--border-color, #313244);
  border-radius: 10px;
  outline: none;
  transition: border-color 0.2s ease;
}

.dialog-input input:focus {
  border-color: var(--accent-color, #89b4fa);
}

.dialog-input input::placeholder {
  color: var(--text-tertiary, #585b70);
}

.dialog-actions {
  display: flex;
  gap: 12px;
  padding: 16px 20px;
  border-top: 1px solid var(--border-color, #313244);
}

.btn-cancel,
.btn-confirm {
  flex: 1;
  padding: 12px 20px;
  font-size: 14px;
  font-weight: 500;
  border-radius: 10px;
  cursor: pointer;
  transition: all 0.2s ease;
}

.btn-cancel {
  color: var(--text-secondary, #a6adc8);
  background: var(--bg-secondary, #181825);
  border: 1px solid var(--border-color, #313244);
}

.btn-cancel:hover {
  background: var(--bg-hover, #45475a);
}

.btn-confirm {
  color: #fff;
  background: var(--accent-color, #89b4fa);
  border: none;
}

.btn-confirm:hover:not(:disabled) {
  background: var(--accent-color-hover, #7aa2f7);
}

.btn-confirm:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}

/* 动画 */
.fade-enter-active,
.fade-leave-active {
  transition: opacity 0.2s ease;
}

.fade-enter-from,
.fade-leave-to {
  opacity: 0;
}

.fade-enter-active .clarification-dialog,
.fade-leave-active .clarification-dialog {
  transition: transform 0.2s ease;
}

.fade-enter-from .clarification-dialog,
.fade-leave-to .clarification-dialog {
  transform: scale(0.95) translateY(10px);
}
</style>


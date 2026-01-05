<script setup lang="ts">
/**
 * 确认对话框组件
 * 
 * 用于高风险操作的二次确认，显示风险等级和变更摘要
 */
import { computed } from 'vue'
import type { ConfirmationInfo, FsmRiskLevel } from '@/types'
import { getFsmRiskLevelColor, getRiskLevelLabel } from '@/types'

const props = defineProps<{
  confirmation: ConfirmationInfo
  visible: boolean
}>()

const emit = defineEmits<{
  (e: 'confirm'): void
  (e: 'cancel'): void
}>()

const riskColor = computed(() => getFsmRiskLevelColor(props.confirmation.riskLevel as FsmRiskLevel))
const riskLabel = computed(() => getRiskLevelLabel(props.confirmation.riskLevel as FsmRiskLevel))

const riskIcon = computed(() => {
  switch (props.confirmation.riskLevel) {
    case 'low': return '✅'
    case 'medium': return '⚠️'
    case 'high': return '🔶'
    case 'critical': return '🛑'
    default: return '❓'
  }
})

function handleConfirm() {
  emit('confirm')
}

function handleCancel() {
  emit('cancel')
}
</script>

<template>
  <Teleport to="body">
    <Transition name="fade">
      <div v-if="visible" class="confirmation-overlay">
        <div class="confirmation-dialog">
          <!-- 标题 -->
          <div class="dialog-header">
            <span class="dialog-icon">{{ riskIcon }}</span>
            <span class="dialog-title">确认操作</span>
            <span 
              class="risk-badge"
              :style="{ backgroundColor: riskColor + '20', color: riskColor }"
            >
              {{ riskLabel }}
            </span>
          </div>

          <!-- 消息 -->
          <div class="dialog-message">
            {{ confirmation.message }}
          </div>

          <!-- 变更摘要 -->
          <div v-if="confirmation.changesSummary.length > 0" class="changes-section">
            <div class="changes-title">将执行以下变更：</div>
            <ul class="changes-list">
              <li 
                v-for="(change, index) in confirmation.changesSummary" 
                :key="index"
              >
                {{ change }}
              </li>
            </ul>
          </div>

          <!-- 警告提示 -->
          <div 
            v-if="confirmation.riskLevel === 'high' || confirmation.riskLevel === 'critical'"
            class="warning-box"
          >
            <span class="warning-icon">⚠️</span>
            <span class="warning-text">
              此操作可能无法撤销，请确认后继续。
            </span>
          </div>

          <!-- 操作按钮 -->
          <div class="dialog-actions">
            <button class="btn-cancel" @click="handleCancel">
              取消
            </button>
            <button 
              class="btn-confirm"
              :style="{ backgroundColor: riskColor }"
              @click="handleConfirm"
            >
              确认执行
            </button>
          </div>
        </div>
      </div>
    </Transition>
  </Teleport>
</template>

<style scoped>
.confirmation-overlay {
  position: fixed;
  inset: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  background: rgba(0, 0, 0, 0.5);
  backdrop-filter: blur(4px);
  z-index: 9999;
}

.confirmation-dialog {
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
  flex: 1;
}

.risk-badge {
  padding: 4px 10px;
  font-size: 12px;
  font-weight: 600;
  border-radius: 20px;
}

.dialog-message {
  padding: 20px;
  font-size: 15px;
  line-height: 1.6;
  color: var(--text-primary, #cdd6f4);
}

.changes-section {
  padding: 0 20px 20px;
}

.changes-title {
  font-size: 13px;
  font-weight: 500;
  color: var(--text-secondary, #a6adc8);
  margin-bottom: 8px;
}

.changes-list {
  margin: 0;
  padding: 0;
  list-style: none;
}

.changes-list li {
  position: relative;
  padding: 8px 12px 8px 28px;
  font-size: 14px;
  color: var(--text-primary, #cdd6f4);
  background: var(--bg-secondary, #181825);
  border-radius: 8px;
  margin-bottom: 6px;
}

.changes-list li::before {
  content: '→';
  position: absolute;
  left: 10px;
  color: var(--accent-color, #89b4fa);
}

.warning-box {
  display: flex;
  align-items: flex-start;
  gap: 10px;
  margin: 0 20px 20px;
  padding: 12px 16px;
  background: rgba(239, 68, 68, 0.1);
  border: 1px solid rgba(239, 68, 68, 0.3);
  border-radius: 10px;
}

.warning-icon {
  font-size: 18px;
  flex-shrink: 0;
}

.warning-text {
  font-size: 13px;
  line-height: 1.5;
  color: #fca5a5;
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
  border: none;
}

.btn-confirm:hover {
  filter: brightness(1.1);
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

.fade-enter-active .confirmation-dialog,
.fade-leave-active .confirmation-dialog {
  transition: transform 0.2s ease;
}

.fade-enter-from .confirmation-dialog,
.fade-leave-to .confirmation-dialog {
  transform: scale(0.95) translateY(10px);
}
</style>


<script setup lang="ts">
/**
 * Flow 进度组件
 * 
 * 显示当前 Flow 的进度和槽位收集状态
 */
import { computed } from 'vue'
import type { FlowInfo } from '@/types'

const props = defineProps<{
  flow: FlowInfo
}>()

const emit = defineEmits<{
  (e: 'cancel'): void
  (e: 'step-back'): void
}>()

const progress = computed(() => {
  if (props.flow.totalSteps === 0) return 0
  return (props.flow.currentStep / props.flow.totalSteps) * 100
})

const remainingSlots = computed(() => props.flow.missingSlots.length)

const expiresIn = computed(() => {
  if (!props.flow.expiresAt) return null
  const now = Date.now()
  const diff = props.flow.expiresAt - now
  if (diff <= 0) return '已过期'
  const minutes = Math.floor(diff / 60000)
  const seconds = Math.floor((diff % 60000) / 1000)
  return `${minutes}:${seconds.toString().padStart(2, '0')}`
})

function handleCancel() {
  emit('cancel')
}

function handleStepBack() {
  emit('step-back')
}
</script>

<template>
  <div class="flow-progress">
    <!-- 标题栏 -->
    <div class="flow-header">
      <div class="flow-info">
        <span class="flow-icon">🔄</span>
        <span class="flow-type">{{ flow.flowType }}</span>
      </div>
      <div class="flow-actions">
        <button 
          v-if="flow.currentStep > 1"
          class="btn-step-back" 
          title="返回上一步"
          @click="handleStepBack"
        >
          ←
        </button>
        <button 
          class="btn-cancel" 
          title="取消"
          @click="handleCancel"
        >
          ✕
        </button>
      </div>
    </div>

    <!-- 进度条 -->
    <div class="progress-bar">
      <div 
        class="progress-fill"
        :style="{ width: `${progress}%` }"
      />
    </div>

    <!-- 进度信息 -->
    <div class="progress-info">
      <span class="step-info">
        步骤 {{ flow.currentStep }} / {{ flow.totalSteps }}
      </span>
      <span v-if="remainingSlots > 0" class="slots-info">
        还需 {{ remainingSlots }} 项信息
      </span>
      <span v-if="expiresIn" class="expires-info">
        {{ expiresIn }}
      </span>
    </div>

    <!-- 已收集的槽位 -->
    <div v-if="Object.keys(flow.collectedSlots).length > 0" class="collected-slots">
      <div 
        v-for="(value, key) in flow.collectedSlots" 
        :key="key"
        class="slot-item"
      >
        <span class="slot-key">{{ key }}:</span>
        <span class="slot-value">{{ value }}</span>
      </div>
    </div>

    <!-- 缺失的槽位 -->
    <div v-if="flow.missingSlots.length > 0" class="missing-slots">
      <span class="missing-label">待填写：</span>
      <span 
        v-for="slot in flow.missingSlots" 
        :key="slot"
        class="missing-slot"
      >
        {{ slot }}
      </span>
    </div>
  </div>
</template>

<style scoped>
.flow-progress {
  padding: 12px 16px;
  background: var(--bg-secondary, #181825);
  border: 1px solid var(--border-color, #313244);
  border-radius: 12px;
  margin-bottom: 12px;
}

.flow-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 10px;
}

.flow-info {
  display: flex;
  align-items: center;
  gap: 8px;
}

.flow-icon {
  font-size: 18px;
}

.flow-type {
  font-size: 14px;
  font-weight: 500;
  color: var(--text-primary, #cdd6f4);
}

.flow-actions {
  display: flex;
  gap: 6px;
}

.btn-step-back,
.btn-cancel {
  width: 28px;
  height: 28px;
  display: flex;
  align-items: center;
  justify-content: center;
  font-size: 14px;
  color: var(--text-secondary, #a6adc8);
  background: var(--bg-card, #1e1e2e);
  border: 1px solid var(--border-color, #313244);
  border-radius: 6px;
  cursor: pointer;
  transition: all 0.2s ease;
}

.btn-step-back:hover,
.btn-cancel:hover {
  color: var(--text-primary, #cdd6f4);
  background: var(--bg-hover, #45475a);
}

.progress-bar {
  height: 4px;
  background: var(--bg-card, #1e1e2e);
  border-radius: 2px;
  overflow: hidden;
  margin-bottom: 8px;
}

.progress-fill {
  height: 100%;
  background: var(--accent-color, #89b4fa);
  border-radius: 2px;
  transition: width 0.3s ease;
}

.progress-info {
  display: flex;
  align-items: center;
  gap: 12px;
  font-size: 12px;
  color: var(--text-secondary, #a6adc8);
}

.step-info {
  font-weight: 500;
}

.slots-info {
  color: var(--accent-color, #89b4fa);
}

.expires-info {
  margin-left: auto;
  color: #f97316;
}

.collected-slots {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  margin-top: 10px;
  padding-top: 10px;
  border-top: 1px solid var(--border-color, #313244);
}

.slot-item {
  display: flex;
  align-items: center;
  gap: 4px;
  padding: 4px 8px;
  background: var(--bg-card, #1e1e2e);
  border-radius: 6px;
  font-size: 12px;
}

.slot-key {
  color: var(--text-secondary, #a6adc8);
}

.slot-value {
  color: var(--text-primary, #cdd6f4);
  font-weight: 500;
}

.missing-slots {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px;
  margin-top: 8px;
  font-size: 12px;
}

.missing-label {
  color: var(--text-tertiary, #585b70);
}

.missing-slot {
  padding: 2px 8px;
  color: #fca5a5;
  background: rgba(239, 68, 68, 0.1);
  border: 1px dashed rgba(239, 68, 68, 0.3);
  border-radius: 4px;
}
</style>


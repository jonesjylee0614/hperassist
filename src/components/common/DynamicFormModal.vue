<script setup lang="ts">
/**
 * 动态表单 Modal 组件
 * 
 * 根据后端返回的 FormSchema 动态渲染表单
 */
import { ref, watch } from 'vue'
import type { FormSchema, FieldType } from '@/types/skill'
import { invoke } from '@/api/bridge'

const props = defineProps<{
  /** 是否显示 */
  visible: boolean
  /** 表单 Schema */
  schema: FormSchema | null
}>()

/** 表单提交结果 */
export interface FormSubmitResult {
  success: boolean
  message: string
  data?: Record<string, unknown>
  formData: Record<string, unknown>
}

const emit = defineEmits<{
  (e: 'close'): void
  (e: 'submit', result: FormSubmitResult): void
}>()

// 表单数据类型
type FormDataValue = string | number | boolean | null

// 表单数据
const formData = ref<Record<string, FormDataValue>>({})
const errors = ref<Record<string, string>>({})
const submitting = ref(false)

// 初始化表单数据
watch(() => props.schema, (schema) => {
  if (schema) {
    const data: Record<string, FormDataValue> = {}
    schema.fields.forEach(field => {
      data[field.name] = field.default_value ?? ''
    })
    formData.value = data
    errors.value = {}
  }
}, { immediate: true })

// 验证表单
function validate(): boolean {
  errors.value = {}
  
  if (!props.schema) return false
  
  for (const field of props.schema.fields) {
    const value = formData.value[field.name]
    
    // 必填检查
    if (field.required && !value) {
      errors.value[field.name] = `${field.label}不能为空`
      continue
    }
    
    // 数值范围检查
    if (field.field_type === 'number' && value !== '') {
      const numValue = Number(value)
      if (field.min !== undefined && numValue < field.min) {
        errors.value[field.name] = `${field.label}不能小于${field.min}`
      }
      if (field.max !== undefined && numValue > field.max) {
        errors.value[field.name] = `${field.label}不能大于${field.max}`
      }
    }
    
    // 正则验证
    if (field.pattern && value) {
      const regex = new RegExp(field.pattern)
      if (!regex.test(String(value))) {
        errors.value[field.name] = `${field.label}格式不正确`
      }
    }
  }
  
  return Object.keys(errors.value).length === 0
}

// 提交表单
async function handleSubmit() {
  if (!validate() || !props.schema) return
  
  submitting.value = true
  
  try {
    // 调用对应的技能执行
    const result = await invoke<{
      success: boolean
      message: string
      data?: Record<string, unknown>
    }>('execute_skill', {
      request: {
        skill_id: props.schema.submit_skill_id,
        arguments: formData.value,
      }
    })
    
    if (result.success) {
      // P2-3: 发出包含真实执行结果的事件
      emit('submit', {
        success: true,
        message: result.message,
        data: result.data,
        formData: { ...formData.value } as Record<string, unknown>,
      })
      emit('close')
    } else {
      // 显示错误
      errors.value._global = result.message
    }
  } catch (e) {
    errors.value._global = e instanceof Error ? e.message : '提交失败'
  } finally {
    submitting.value = false
  }
}

// 关闭
function handleClose() {
  if (!submitting.value) {
    emit('close')
  }
}

// 获取字段组件类型
function getInputType(fieldType: FieldType): string {
  switch (fieldType) {
    case 'text': return 'text'
    case 'number': return 'number'
    case 'date': return 'date'
    case 'datetime': return 'datetime-local'
    default: return 'text'
  }
}
</script>

<template>
  <Teleport to="body">
    <Transition name="modal">
      <div
        v-if="visible && schema"
        class="modal-overlay"
        @click.self="handleClose"
      >
        <div class="modal-container">
          <!-- 头部 -->
          <div class="modal-header">
            <h2 class="modal-title">{{ schema.title }}</h2>
            <button
              class="modal-close"
              @click="handleClose"
              :disabled="submitting"
            >
              <svg class="w-5 h-5" fill="none" viewBox="0 0 24 24" stroke="currentColor">
                <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M6 18L18 6M6 6l12 12" />
              </svg>
            </button>
          </div>
          
          <!-- 描述 -->
          <p v-if="schema.description" class="modal-description">
            {{ schema.description }}
          </p>
          
          <!-- 全局错误 -->
          <div v-if="errors._global" class="error-banner">
            {{ errors._global }}
          </div>
          
          <!-- 表单字段 -->
          <form @submit.prevent="handleSubmit" class="modal-form">
            <div
              v-for="field in schema.fields"
              :key="field.name"
              class="form-field"
            >
              <label :for="field.name" class="field-label">
                {{ field.label }}
                <span v-if="field.required" class="required">*</span>
              </label>
              
              <!-- 文本输入 -->
              <input
                v-if="['text', 'number', 'date', 'datetime'].includes(field.field_type)"
                :id="field.name"
                v-model="formData[field.name]"
                :type="getInputType(field.field_type)"
                :placeholder="field.placeholder"
                :disabled="submitting"
                class="field-input"
                :class="{ 'has-error': errors[field.name] }"
              />
              
              <!-- 多行文本 -->
              <textarea
                v-else-if="field.field_type === 'textarea'"
                :id="field.name"
                :value="String(formData[field.name] ?? '')"
                @input="formData[field.name] = ($event.target as HTMLTextAreaElement).value"
                :placeholder="field.placeholder"
                :disabled="submitting"
                rows="3"
                class="field-textarea"
                :class="{ 'has-error': errors[field.name] }"
              />
              
              <!-- 下拉选择 -->
              <select
                v-else-if="field.field_type === 'select'"
                :id="field.name"
                v-model="formData[field.name]"
                :disabled="submitting"
                class="field-select"
                :class="{ 'has-error': errors[field.name] }"
              >
                <option
                  v-for="opt in field.options"
                  :key="opt.value"
                  :value="opt.value"
                >
                  {{ opt.label }}
                </option>
              </select>
              
              <!-- 复选框 -->
              <div v-else-if="field.field_type === 'checkbox'" class="checkbox-wrapper">
                <input
                  :id="field.name"
                  v-model="formData[field.name]"
                  type="checkbox"
                  :disabled="submitting"
                  class="field-checkbox"
                />
                <span class="checkbox-label">{{ field.placeholder || '是' }}</span>
              </div>
              
              <!-- 帮助文本 -->
              <p v-if="field.help_text" class="field-help">
                {{ field.help_text }}
              </p>
              
              <!-- 错误信息 -->
              <p v-if="errors[field.name]" class="field-error">
                {{ errors[field.name] }}
              </p>
            </div>
            
            <!-- 按钮 -->
            <div class="modal-actions">
              <button
                type="button"
                class="btn-cancel"
                @click="handleClose"
                :disabled="submitting"
              >
                {{ schema.cancel_label || '取消' }}
              </button>
              <button
                type="submit"
                class="btn-submit"
                :disabled="submitting"
              >
                <span v-if="submitting" class="loading-spinner" />
                {{ schema.submit_label }}
              </button>
            </div>
          </form>
        </div>
      </div>
    </Transition>
  </Teleport>
</template>

<style scoped>
.modal-overlay {
  position: fixed;
  inset: 0;
  background: rgba(0, 0, 0, 0.6);
  backdrop-filter: blur(4px);
  display: flex;
  align-items: center;
  justify-content: center;
  z-index: 1000;
  padding: 16px;
}

.modal-container {
  background: #1a1a1a;
  border: 1px solid #333;
  border-radius: 12px;
  width: 100%;
  max-width: 480px;
  max-height: 90vh;
  overflow-y: auto;
  box-shadow: 0 20px 60px rgba(0, 0, 0, 0.5);
}

.modal-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 16px 20px;
  border-bottom: 1px solid #333;
}

.modal-title {
  font-size: 18px;
  font-weight: 600;
  color: #f0f0f0;
  margin: 0;
}

.modal-close {
  background: none;
  border: none;
  color: #888;
  cursor: pointer;
  padding: 4px;
  border-radius: 4px;
  transition: all 0.2s;
}

.modal-close:hover {
  color: #f0f0f0;
  background: #333;
}

.modal-close:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}

.modal-description {
  padding: 12px 20px 0;
  color: #888;
  font-size: 14px;
  margin: 0;
}

.error-banner {
  margin: 12px 20px 0;
  padding: 10px 12px;
  background: rgba(239, 68, 68, 0.1);
  border: 1px solid rgba(239, 68, 68, 0.3);
  border-radius: 6px;
  color: #ef4444;
  font-size: 14px;
}

.modal-form {
  padding: 20px;
}

.form-field {
  margin-bottom: 16px;
}

.field-label {
  display: block;
  font-size: 14px;
  font-weight: 500;
  color: #d0d0d0;
  margin-bottom: 6px;
}

.required {
  color: #ef4444;
  margin-left: 2px;
}

.field-input,
.field-textarea,
.field-select {
  width: 100%;
  background: #252525;
  border: 1px solid #444;
  border-radius: 6px;
  padding: 10px 12px;
  font-size: 14px;
  color: #f0f0f0;
  transition: all 0.2s;
}

.field-input:focus,
.field-textarea:focus,
.field-select:focus {
  outline: none;
  border-color: #6366f1;
  box-shadow: 0 0 0 3px rgba(99, 102, 241, 0.1);
}

.field-input:disabled,
.field-textarea:disabled,
.field-select:disabled {
  opacity: 0.6;
  cursor: not-allowed;
}

.has-error {
  border-color: #ef4444 !important;
}

.field-textarea {
  resize: vertical;
  min-height: 80px;
}

.checkbox-wrapper {
  display: flex;
  align-items: center;
  gap: 8px;
}

.field-checkbox {
  width: 18px;
  height: 18px;
  accent-color: #6366f1;
}

.checkbox-label {
  font-size: 14px;
  color: #d0d0d0;
}

.field-help {
  font-size: 12px;
  color: #666;
  margin: 4px 0 0;
}

.field-error {
  font-size: 12px;
  color: #ef4444;
  margin: 4px 0 0;
}

.modal-actions {
  display: flex;
  gap: 12px;
  justify-content: flex-end;
  margin-top: 24px;
  padding-top: 16px;
  border-top: 1px solid #333;
}

.btn-cancel,
.btn-submit {
  padding: 10px 20px;
  border-radius: 6px;
  font-size: 14px;
  font-weight: 500;
  cursor: pointer;
  transition: all 0.2s;
}

.btn-cancel {
  background: #333;
  border: 1px solid #444;
  color: #d0d0d0;
}

.btn-cancel:hover:not(:disabled) {
  background: #444;
}

.btn-submit {
  background: linear-gradient(135deg, #6366f1 0%, #8b5cf6 100%);
  border: none;
  color: white;
  display: flex;
  align-items: center;
  gap: 8px;
}

.btn-submit:hover:not(:disabled) {
  transform: translateY(-1px);
  box-shadow: 0 4px 12px rgba(99, 102, 241, 0.4);
}

.btn-cancel:disabled,
.btn-submit:disabled {
  opacity: 0.6;
  cursor: not-allowed;
}

.loading-spinner {
  width: 16px;
  height: 16px;
  border: 2px solid rgba(255, 255, 255, 0.3);
  border-top-color: white;
  border-radius: 50%;
  animation: spin 0.8s linear infinite;
}

@keyframes spin {
  to { transform: rotate(360deg); }
}

/* 过渡动画 */
.modal-enter-active,
.modal-leave-active {
  transition: opacity 0.2s ease;
}

.modal-enter-active .modal-container,
.modal-leave-active .modal-container {
  transition: transform 0.2s ease;
}

.modal-enter-from,
.modal-leave-to {
  opacity: 0;
}

.modal-enter-from .modal-container,
.modal-leave-to .modal-container {
  transform: scale(0.95) translateY(-10px);
}
</style>


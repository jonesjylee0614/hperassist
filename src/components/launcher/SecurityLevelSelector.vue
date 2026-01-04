<script setup lang="ts">
import { computed } from 'vue'
import type { SecurityLevel } from '@/types'
import { SecurityLevelNames, SecurityLevelDescriptions } from '@/types'

const props = defineProps<{
  modelValue: SecurityLevel
}>()

const emit = defineEmits<{
  'update:modelValue': [value: SecurityLevel]
}>()

const levels: SecurityLevel[] = [0, 1, 2, 3]

const currentLevel = computed(() => props.modelValue)

function selectLevel(level: SecurityLevel) {
  emit('update:modelValue', level)
}

function getLevelColor(level: SecurityLevel) {
  switch (level) {
    case 0: return 'bg-security-public'
    case 1: return 'bg-security-personal'
    case 2: return 'bg-security-secret'
    case 3: return 'bg-security-airgapped'
  }
}

function getLevelIcon(level: SecurityLevel) {
  switch (level) {
    case 0: return '🌐'  // 公开
    case 1: return '👤'  // 个人
    case 2: return '🔒'  // 秘密
    case 3: return '🛡️'  // 隔离
  }
}
</script>

<template>
  <div class="security-selector flex items-center gap-1">
    <button
      v-for="level in levels"
      :key="level"
      class="security-option relative group"
      :class="[
        currentLevel === level 
          ? 'opacity-100' 
          : 'opacity-40 hover:opacity-70'
      ]"
      :title="`${SecurityLevelNames[level]}: ${SecurityLevelDescriptions[level]}`"
      @click="selectLevel(level)"
    >
      <!-- 指示点 -->
      <span 
        class="block w-3 h-3 rounded-full transition-all"
        :class="[
          getLevelColor(level),
          currentLevel === level ? 'scale-100 ring-2 ring-offset-2 ring-offset-dark-800' : 'scale-75'
        ]"
        :style="{ '--tw-ring-color': `var(--color-${getLevelColor(level).replace('bg-', '')})` }"
      />
      
      <!-- Tooltip -->
      <div 
        class="absolute bottom-full left-1/2 -translate-x-1/2 mb-2 px-2 py-1 
               bg-dark-700 rounded text-xs whitespace-nowrap opacity-0 
               group-hover:opacity-100 transition-opacity pointer-events-none z-10"
      >
        <div class="font-medium text-dark-100">
          {{ getLevelIcon(level) }} {{ SecurityLevelNames[level] }}
        </div>
        <div class="text-dark-400 text-[10px] max-w-[150px] truncate">
          {{ SecurityLevelDescriptions[level] }}
        </div>
        <!-- 小箭头 -->
        <div class="absolute top-full left-1/2 -translate-x-1/2 border-4 border-transparent border-t-dark-700" />
      </div>
    </button>
    
    <!-- 当前等级文字 -->
    <span class="ml-2 text-xs text-dark-400">
      {{ SecurityLevelNames[currentLevel] }}
    </span>
  </div>
</template>

<style scoped>
.security-option {
  @apply p-1.5 rounded-lg transition-all;
}

.security-option:hover {
  @apply bg-dark-700/50;
}
</style>


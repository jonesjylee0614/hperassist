<script setup lang="ts">
import { computed, ref, onMounted } from 'vue'
import { useSettingsStore } from '@/stores/settings'
import { useSecurityStore } from '@/stores/security'
import { SecurityLevelNames, SecurityLevelDescriptions } from '@/types'
import type { SecurityLevel } from '@/types'
import { invoke } from '@/api/bridge'
import SkillManager from '@/components/settings/SkillManager.vue'

const API_BASE = 'http://localhost:3721'

const settingsStore = useSettingsStore()
const securityStore = useSecurityStore()

const settings = computed(() => settingsStore.settings)

// LLM 可用性检查
const llmAvailability = ref<{
  localAvailable: boolean
  bailianAvailable: boolean
  localModels: string[]
  bailianModels: string[]
} | null>(null)

// Agent 工具列表
const agentTools = ref<{
  name: string
  description: string
  risk_level: string
  parameters: { name: string; param_type: string; description: string; required: boolean }[]
}[]>([])

// 模型级别配置
const modelTiers = ref<{
  tier: string
  model: string
  description: string
  use_cases: string[]
}[]>([])

// 模型配置
const modelConfig = ref<{
  basic: string
  standard: string
  advanced: string
}>({
  basic: 'qwen-turbo',
  standard: 'qwen-plus',
  advanced: 'qwen3-max',
})

// 加载 Agent 工具列表
async function loadAgentTools() {
  try {
    const response = await fetch(`${API_BASE}/api/agent/tools`)
    if (response.ok) {
      agentTools.value = await response.json()
    }
  } catch (e) {
    console.error('Failed to load agent tools:', e)
  }
}

// 加载模型级别配置
async function loadModelTiers() {
  try {
    const response = await fetch(`${API_BASE}/api/agent/model-tiers`)
    if (response.ok) {
      modelTiers.value = await response.json()
    }
  } catch (e) {
    console.error('Failed to load model tiers:', e)
  }
}

// 加载模型配置
async function loadModelConfig() {
  try {
    const response = await fetch(`${API_BASE}/api/agent/model-config`)
    if (response.ok) {
      modelConfig.value = await response.json()
    }
  } catch (e) {
    console.error('Failed to load model config:', e)
  }
}

// 更新模型配置
async function updateModelConfig() {
  try {
    const response = await fetch(`${API_BASE}/api/agent/model-config`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(modelConfig.value),
    })
    if (response.ok) {
      await loadModelTiers()
    }
  } catch (e) {
    console.error('Failed to update model config:', e)
  }
}

onMounted(async () => {
  try {
    llmAvailability.value = await invoke('check_llm_availability')
  } catch (e) {
    console.error('Failed to check LLM availability:', e)
  }
  
  // 加载 Agent 和模型配置
  await Promise.all([
    loadAgentTools(),
    loadModelTiers(),
    loadModelConfig(),
  ])
})

function updateDefaultSecurityLevel(level: SecurityLevel) {
  settingsStore.updateSetting('defaultSecurityLevel', level)
  securityStore.setDefaultSecurityLevel(level)
}

function updateLLMProvider(provider: 'local' | 'bailian') {
  settingsStore.updateSetting('llmProvider', provider)
}

function updateBailianModel(model: 'qwen-max' | 'qwen-plus' | 'qwen-turbo' | 'qwen-long') {
  settingsStore.updateSetting('bailianModel', model)
}

function updateOllamaModel(model: string) {
  settingsStore.updateSetting('ollamaModel', model)
}

function updateOllamaEndpoint(endpoint: string) {
  settingsStore.updateSetting('ollamaEndpoint', endpoint)
}

// 百炼模型列表
const bailianModels = [
  { value: 'qwen-max', label: 'Qwen-Max', desc: '最强大，适合复杂任务' },
  { value: 'qwen-plus', label: 'Qwen-Plus', desc: '平衡性能和成本' },
  { value: 'qwen-turbo', label: 'Qwen-Turbo', desc: '快速响应，成本最低' },
  { value: 'qwen-long', label: 'Qwen-Long', desc: '支持超长上下文' },
]
</script>

<template>
  <div class="settings-view h-full flex flex-col">
      <!-- 页面标题 -->
      <header class="px-6 py-4 border-b border-dark-800">
        <h1 class="text-xl font-semibold text-dark-100">设置</h1>
        <p class="text-sm text-dark-500 mt-1">
          自定义你的 HyperAssist 体验
        </p>
      </header>

      <!-- 设置内容 -->
      <div class="flex-1 overflow-auto">
        <div class="max-w-2xl mx-auto p-6 space-y-8">
          
          <!-- 隐私与安全 -->
          <section class="card">
            <h2 class="text-lg font-semibold text-dark-100 mb-4">隐私与安全</h2>
            
            <div class="space-y-4">
              <!-- 默认安全等级 -->
              <div>
                <label class="block text-sm font-medium text-dark-300 mb-2">默认安全等级</label>
                <div class="grid grid-cols-2 gap-3">
                  <button
                    v-for="level in [0, 1, 2, 3] as SecurityLevel[]"
                    :key="level"
                    class="p-3 rounded-lg border text-left transition-all"
                    :class="settings.defaultSecurityLevel === level 
                      ? 'border-brand-500 bg-brand-500/10' 
                      : 'border-dark-700 bg-dark-800 hover:border-dark-600'"
                    @click="updateDefaultSecurityLevel(level)"
                  >
                    <div class="flex items-center gap-2 mb-1">
                      <span 
                        class="w-2 h-2 rounded-full"
                        :class="{
                          'bg-security-public': level === 0,
                          'bg-security-personal': level === 1,
                          'bg-security-secret': level === 2,
                          'bg-security-airgapped': level === 3,
                        }"
                      />
                      <span class="font-medium text-dark-200">
                        L{{ level }} {{ SecurityLevelNames[level] }}
                      </span>
                    </div>
                    <p class="text-xs text-dark-500">
                      {{ SecurityLevelDescriptions[level] }}
                    </p>
                  </button>
                </div>
              </div>

              <!-- 自动锁定 -->
              <div>
                <label class="block text-sm font-medium text-dark-300 mb-2">自动锁定</label>
                <select 
                  :value="settings.autoLockTimeout"
                  class="input-base"
                  @change="settingsStore.updateSetting('autoLockTimeout', Number(($event.target as HTMLSelectElement).value))"
                >
                  <option :value="0">从不</option>
                  <option :value="5">5 分钟</option>
                  <option :value="15">15 分钟</option>
                  <option :value="30">30 分钟</option>
                  <option :value="60">1 小时</option>
                </select>
              </div>
            </div>
          </section>

          <!-- LLM 设置 -->
          <section class="card">
            <h2 class="text-lg font-semibold text-dark-100 mb-4">AI 模型</h2>
            
            <div class="space-y-6">
              <!-- 模型服务选择 -->
              <div>
                <label class="block text-sm font-medium text-dark-300 mb-2">模型服务</label>
                <div class="grid grid-cols-2 gap-3">
                  <button
                    class="p-3 rounded-lg border text-left transition-all"
                    :class="settings.llmProvider === 'bailian' 
                      ? 'border-brand-500 bg-brand-500/10' 
                      : 'border-dark-700 bg-dark-800 hover:border-dark-600'"
                    @click="updateLLMProvider('bailian')"
                  >
                    <div class="flex items-center gap-2">
                      <span class="font-medium text-dark-200">百炼 (通义千问)</span>
                      <span 
                        v-if="llmAvailability?.bailianAvailable" 
                        class="w-2 h-2 rounded-full bg-green-500"
                        title="已配置"
                      />
                    </div>
                    <p class="text-xs text-dark-500 mt-1">阿里云大模型服务</p>
                  </button>
                  <button
                    class="p-3 rounded-lg border text-left transition-all"
                    :class="settings.llmProvider === 'local' 
                      ? 'border-brand-500 bg-brand-500/10' 
                      : 'border-dark-700 bg-dark-800 hover:border-dark-600'"
                    @click="updateLLMProvider('local')"
                  >
                    <div class="flex items-center gap-2">
                      <span class="font-medium text-dark-200">本地模型 (Ollama)</span>
                      <span 
                        v-if="llmAvailability?.localAvailable" 
                        class="w-2 h-2 rounded-full bg-green-500"
                        title="服务运行中"
                      />
                    </div>
                    <p class="text-xs text-dark-500 mt-1">本地运行，完全私密</p>
                  </button>
                </div>
              </div>

              <!-- 百炼模型选择 -->
              <div v-if="settings.llmProvider === 'bailian'" class="space-y-3">
                <label class="block text-sm font-medium text-dark-300">百炼模型</label>
                <div class="grid grid-cols-2 gap-2">
                  <button
                    v-for="model in bailianModels"
                    :key="model.value"
                    class="p-2.5 rounded-lg border text-left transition-all text-sm"
                    :class="settings.bailianModel === model.value 
                      ? 'border-brand-500 bg-brand-500/10' 
                      : 'border-dark-700 bg-dark-800 hover:border-dark-600'"
                    @click="updateBailianModel(model.value as any)"
                  >
                    <span class="font-medium text-dark-200">{{ model.label }}</span>
                    <p class="text-xs text-dark-500 mt-0.5">{{ model.desc }}</p>
                  </button>
                </div>
                <p class="text-xs text-dark-500">
                  需要设置环境变量 <code class="px-1 py-0.5 bg-dark-700 rounded">BAILIAN_API_KEY</code>
                </p>
              </div>

              <!-- Ollama 配置 -->
              <div v-if="settings.llmProvider === 'local'" class="space-y-4">
                <!-- 模型名称 -->
                <div>
                  <label class="block text-sm font-medium text-dark-300 mb-2">Ollama 模型</label>
                  <div class="flex gap-2">
                    <input
                      type="text"
                      :value="settings.ollamaModel"
                      class="input-base flex-1"
                      placeholder="qwen2.5:7b"
                      @change="updateOllamaModel(($event.target as HTMLInputElement).value)"
                    />
                  </div>
                  <div v-if="llmAvailability?.localModels?.length" class="mt-2 flex flex-wrap gap-1.5">
                    <button
                      v-for="model in llmAvailability.localModels"
                      :key="model"
                      class="px-2 py-1 text-xs rounded bg-dark-700 text-dark-300 hover:bg-dark-600 transition-colors"
                      @click="updateOllamaModel(model)"
                    >
                      {{ model }}
                    </button>
                  </div>
                </div>

                <!-- 服务端点 -->
                <div>
                  <label class="block text-sm font-medium text-dark-300 mb-2">Ollama 服务地址</label>
                  <input
                    type="text"
                    :value="settings.ollamaEndpoint"
                    class="input-base"
                    placeholder="http://localhost:11434"
                    @change="updateOllamaEndpoint(($event.target as HTMLInputElement).value)"
                  />
                  <p class="text-xs text-dark-500 mt-1">
                    默认: http://localhost:11434
                  </p>
                </div>
              </div>
            </div>
          </section>

          <!-- 快捷键 -->
          <section class="card">
            <h2 class="text-lg font-semibold text-dark-100 mb-4">快捷键</h2>
            
            <div class="space-y-3">
              <div class="flex items-center justify-between py-2">
                <div>
                  <span class="text-dark-300">AI 命令</span>
                  <p class="text-xs text-dark-500">唤醒 AI 命令窗口</p>
                </div>
                <kbd class="px-3 py-1.5 bg-dark-700 rounded-lg text-sm text-dark-300">
                  {{ settings.globalHotkey }}
                </kbd>
              </div>
              <div class="flex items-center justify-between py-2">
                <div>
                  <span class="text-dark-300">快速记录</span>
                  <p class="text-xs text-dark-500">打开快速记录窗口</p>
                </div>
                <kbd class="px-3 py-1.5 bg-dark-700 rounded-lg text-sm text-dark-300">
                  {{ settings.launcherHotkey }}
                </kbd>
              </div>
              <div class="flex items-center justify-between py-2">
                <div>
                  <span class="text-dark-300">快速搜索</span>
                  <p class="text-xs text-dark-500">搜索记录</p>
                </div>
                <kbd class="px-3 py-1.5 bg-dark-700 rounded-lg text-sm text-dark-300">
                  Ctrl + K
                </kbd>
              </div>
            </div>
          </section>

          <!-- 同步设置 -->
          <section class="card">
            <h2 class="text-lg font-semibold text-dark-100 mb-4">同步</h2>
            
            <div class="space-y-4">
              <div class="flex items-center justify-between">
                <div>
                  <p class="text-dark-200">自动同步</p>
                  <p class="text-xs text-dark-500">保持多设备数据一致</p>
                </div>
                <button
                  class="relative w-12 h-6 rounded-full transition-colors"
                  :class="settings.autoSync ? 'bg-brand-600' : 'bg-dark-700'"
                  @click="settingsStore.updateSetting('autoSync', !settings.autoSync)"
                >
                  <span 
                    class="absolute top-1 w-4 h-4 bg-white rounded-full transition-transform"
                    :class="settings.autoSync ? 'left-7' : 'left-1'"
                  />
                </button>
              </div>
            </div>
          </section>

          <!-- AI 多模型路由配置 -->
          <section class="card">
            <h2 class="text-lg font-semibold text-dark-100 mb-4">AI 多模型路由</h2>
            <p class="text-sm text-dark-500 mb-4">
              根据任务复杂度自动选择合适的模型级别
            </p>
            
            <div class="space-y-4">
              <!-- 模型级别配置 -->
              <div v-for="tier in modelTiers" :key="tier.tier" class="p-4 bg-dark-800 rounded-lg">
                <div class="flex items-center justify-between mb-2">
                  <div>
                    <span class="font-medium text-dark-200">{{ tier.description }}</span>
                    <span class="ml-2 px-2 py-0.5 text-xs rounded bg-dark-700 text-dark-400">
                      {{ tier.tier }}
                    </span>
                  </div>
                  <span class="text-sm text-brand-400 font-mono">{{ tier.model }}</span>
                </div>
                <div class="flex flex-wrap gap-1.5 mt-2">
                  <span 
                    v-for="useCase in tier.use_cases" 
                    :key="useCase"
                    class="px-2 py-1 text-xs rounded bg-dark-700 text-dark-400"
                  >
                    {{ useCase }}
                  </span>
                </div>
              </div>
              
              <!-- 自定义模型配置 -->
              <div class="border-t border-dark-700 pt-4 mt-4">
                <h3 class="text-sm font-medium text-dark-300 mb-3">自定义模型配置</h3>
                <div class="grid grid-cols-3 gap-3">
                  <div>
                    <label class="block text-xs text-dark-500 mb-1">初级模型</label>
                    <input 
                      v-model="modelConfig.basic"
                      type="text"
                      class="input-base text-sm"
                      placeholder="qwen-turbo"
                      @change="updateModelConfig"
                    />
                  </div>
                  <div>
                    <label class="block text-xs text-dark-500 mb-1">中级模型</label>
                    <input 
                      v-model="modelConfig.standard"
                      type="text"
                      class="input-base text-sm"
                      placeholder="qwen-plus"
                      @change="updateModelConfig"
                    />
                  </div>
                  <div>
                    <label class="block text-xs text-dark-500 mb-1">高级模型</label>
                    <input 
                      v-model="modelConfig.advanced"
                      type="text"
                      class="input-base text-sm"
                      placeholder="qwen3-max"
                      @change="updateModelConfig"
                    />
                  </div>
                </div>
              </div>
            </div>
          </section>

          <!-- Agent 工具列表 -->
          <section class="card">
            <h2 class="text-lg font-semibold text-dark-100 mb-4">Agent 可用工具</h2>
            <p class="text-sm text-dark-500 mb-4">
              AI Agent 可以调用以下工具来完成任务
            </p>
            
            <div class="space-y-3">
              <div 
                v-for="tool in agentTools" 
                :key="tool.name"
                class="p-4 bg-dark-800 rounded-lg"
              >
                <div class="flex items-center justify-between mb-2">
                  <div class="flex items-center gap-2">
                    <span class="font-mono text-sm text-brand-400">{{ tool.name }}</span>
                    <span 
                      class="px-2 py-0.5 text-xs rounded"
                      :class="tool.risk_level.includes('R0') 
                        ? 'bg-green-500/20 text-green-400' 
                        : 'bg-yellow-500/20 text-yellow-400'"
                    >
                      {{ tool.risk_level }}
                    </span>
                  </div>
                </div>
                <p class="text-sm text-dark-400 mb-2">{{ tool.description }}</p>
                <div class="flex flex-wrap gap-2">
                  <span 
                    v-for="param in tool.parameters"
                    :key="param.name"
                    class="px-2 py-1 text-xs rounded bg-dark-700"
                    :class="param.required ? 'text-dark-300' : 'text-dark-500'"
                  >
                    {{ param.name }}: {{ param.param_type }}
                    <span v-if="param.required" class="text-red-400">*</span>
                  </span>
                </div>
              </div>
            </div>
          </section>

          <!-- Skill 管理 -->
          <section class="card">
            <h2 class="text-lg font-semibold text-dark-100 mb-4">Skill 技能管理</h2>
            <p class="text-sm text-dark-500 mb-4">
              管理系统中的所有技能，包括内置技能和 MCP 扩展技能
            </p>
            <SkillManager />
          </section>

        </div>
      </div>
  </div>
</template>

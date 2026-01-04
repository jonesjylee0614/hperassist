<script setup lang="ts">
/**
 * Skill 管理组件
 * 展示和管理系统中的 Skills
 */
import { ref, onMounted, computed } from 'vue'
import { invoke } from '../../api/bridge'
import type {
  SkillBrief,
  Skill,
  SkillStatsResponse,
  ListSkillsResponse,
  SkillDetailResponse,
} from '../../types/skill'
import { getRiskLevelColor, getRiskLevelText, getSourceTypeText } from '../../types/skill'

// 状态
const skills = ref<SkillBrief[]>([])
const stats = ref<SkillStatsResponse | null>(null)
const selectedSkill = ref<Skill | null>(null)
const loading = ref(false)
const error = ref('')
const searchQuery = ref('')
const filterTag = ref('')
const showDetail = ref(false)

// 计算属性：过滤后的 Skills
const filteredSkills = computed(() => {
  let result = skills.value

  // 搜索过滤
  if (searchQuery.value) {
    const query = searchQuery.value.toLowerCase()
    result = result.filter(
      (s) =>
        s.id.toLowerCase().includes(query) ||
        s.name.toLowerCase().includes(query) ||
        s.description_short.toLowerCase().includes(query)
    )
  }

  // 标签过滤
  if (filterTag.value) {
    result = result.filter((s) => s.tags.includes(filterTag.value))
  }

  return result
})

// 所有可用标签
const availableTags = computed(() => {
  const tags = new Set<string>()
  skills.value.forEach((s) => s.tags.forEach((t) => tags.add(t)))
  return Array.from(tags).sort()
})

// 加载 Skills
async function loadSkills() {
  loading.value = true
  error.value = ''
  try {
    const response = await invoke<ListSkillsResponse>('list_skills', {})
    skills.value = response.skills
  } catch (e) {
    error.value = `加载 Skills 失败: ${e}`
    console.error(e)
  } finally {
    loading.value = false
  }
}

// 加载统计
async function loadStats() {
  try {
    stats.value = await invoke<SkillStatsResponse>('get_skill_stats', {})
  } catch (e) {
    console.error('加载统计失败:', e)
  }
}

// 查看详情
async function viewDetail(skillId: string) {
  try {
    const response = await invoke<SkillDetailResponse>('get_skill_detail', {
      skill_id: skillId,
    })
    if (response.found && response.skill) {
      selectedSkill.value = response.skill
      showDetail.value = true
    }
  } catch (e) {
    console.error('加载详情失败:', e)
  }
}

// 关闭详情
function closeDetail() {
  showDetail.value = false
  selectedSkill.value = null
}

// 格式化 JSON
function formatJson(obj: unknown): string {
  return JSON.stringify(obj, null, 2)
}

// 初始化
onMounted(() => {
  loadSkills()
  loadStats()
})
</script>

<template>
  <div class="skill-manager">
    <!-- 头部统计 -->
    <div v-if="stats" class="stats-grid">
      <div class="stat-card">
        <div class="stat-value">{{ stats.total_skills }}</div>
        <div class="stat-label">总 Skills</div>
      </div>
      <div class="stat-card">
        <div class="stat-value">{{ stats.builtin_count }}</div>
        <div class="stat-label">内置</div>
      </div>
      <div class="stat-card">
        <div class="stat-value">{{ stats.mcp_count }}</div>
        <div class="stat-label">MCP</div>
      </div>
      <div class="stat-card">
        <div class="stat-value">{{ stats.enabled_count }}</div>
        <div class="stat-label">已启用</div>
      </div>
    </div>

    <!-- 搜索和过滤 -->
    <div class="filters">
      <input
        v-model="searchQuery"
        type="text"
        placeholder="搜索 Skills..."
        class="search-input"
      />
      <select v-model="filterTag" class="tag-filter">
        <option value="">所有标签</option>
        <option v-for="tag in availableTags" :key="tag" :value="tag">
          {{ tag }}
        </option>
      </select>
      <button class="refresh-btn" @click="loadSkills" :disabled="loading">
        {{ loading ? '加载中...' : '刷新' }}
      </button>
    </div>

    <!-- 错误提示 -->
    <div v-if="error" class="error-message">{{ error }}</div>

    <!-- Skills 列表 -->
    <div class="skills-list">
      <div
        v-for="skill in filteredSkills"
        :key="skill.id"
        class="skill-card"
        @click="viewDetail(skill.id)"
      >
        <div class="skill-header">
          <span class="skill-name">{{ skill.name }}</span>
          <span :class="['risk-badge', getRiskLevelColor(skill.risk_level)]">
            {{ getRiskLevelText(skill.risk_level) }}
          </span>
        </div>
        <div class="skill-id">{{ skill.id }}</div>
        <div class="skill-desc">{{ skill.description_short }}</div>
        <div class="skill-tags">
          <span v-for="tag in skill.tags" :key="tag" class="tag">{{ tag }}</span>
        </div>
      </div>
    </div>

    <!-- 空状态 -->
    <div v-if="!loading && filteredSkills.length === 0" class="empty-state">
      <p>没有找到匹配的 Skills</p>
    </div>

    <!-- 详情弹窗 -->
    <Teleport to="body">
      <div v-if="showDetail && selectedSkill" class="modal-overlay" @click.self="closeDetail">
        <div class="modal-content">
          <div class="modal-header">
            <h2>{{ selectedSkill.name }}</h2>
            <button class="close-btn" @click="closeDetail">×</button>
          </div>

          <div class="modal-body">
            <!-- 基本信息 -->
            <section class="detail-section">
              <h3>基本信息</h3>
              <div class="detail-grid">
                <div class="detail-item">
                  <label>ID</label>
                  <span>{{ selectedSkill.id }}</span>
                </div>
                <div class="detail-item">
                  <label>版本</label>
                  <span>{{ selectedSkill.version }}</span>
                </div>
                <div class="detail-item">
                  <label>风险等级</label>
                  <span :class="getRiskLevelColor(selectedSkill.risk_level)">
                    {{ getRiskLevelText(selectedSkill.risk_level) }}
                  </span>
                </div>
                <div class="detail-item">
                  <label>来源</label>
                  <span>{{ getSourceTypeText(selectedSkill.source) }}</span>
                </div>
              </div>
            </section>

            <!-- 描述 -->
            <section class="detail-section">
              <h3>描述</h3>
              <p>{{ selectedSkill.description_long }}</p>
            </section>

            <!-- 别名 -->
            <section v-if="selectedSkill.aliases.length > 0" class="detail-section">
              <h3>别名</h3>
              <div class="alias-list">
                <span v-for="alias in selectedSkill.aliases" :key="alias" class="alias">
                  {{ alias }}
                </span>
              </div>
            </section>

            <!-- 参数 Schema -->
            <section class="detail-section">
              <h3>参数 Schema</h3>
              <pre class="code-block">{{ formatJson(selectedSkill.args_schema) }}</pre>
            </section>

            <!-- 示例 -->
            <section v-if="selectedSkill.examples.length > 0" class="detail-section">
              <h3>示例</h3>
              <div v-for="(example, idx) in selectedSkill.examples" :key="idx" class="example-item">
                <div class="example-input">
                  <strong>输入:</strong> {{ example.input_text }}
                </div>
                <div class="example-args">
                  <strong>参数:</strong>
                  <code>{{ formatJson(example.arguments) }}</code>
                </div>
              </div>
            </section>

            <!-- 能力特性 -->
            <section class="detail-section">
              <h3>能力特性</h3>
              <div class="capabilities">
                <span v-if="selectedSkill.capabilities.streaming" class="capability">流式输出</span>
                <span v-if="selectedSkill.capabilities.dry_run" class="capability">预演模式</span>
                <span v-if="selectedSkill.capabilities.pagination" class="capability">分页</span>
                <span v-if="selectedSkill.capabilities.cancellable" class="capability">可取消</span>
                <span v-if="selectedSkill.idempotent" class="capability">幂等</span>
              </div>
            </section>
          </div>
        </div>
      </div>
    </Teleport>
  </div>
</template>

<style scoped>
.skill-manager {
  padding: 20px;
}

.stats-grid {
  display: grid;
  grid-template-columns: repeat(4, 1fr);
  gap: 16px;
  margin-bottom: 24px;
}

.stat-card {
  background: var(--bg-secondary);
  border-radius: 8px;
  padding: 16px;
  text-align: center;
}

.stat-value {
  font-size: 32px;
  font-weight: bold;
  color: var(--color-primary);
}

.stat-label {
  color: var(--text-secondary);
  font-size: 14px;
}

.filters {
  display: flex;
  gap: 12px;
  margin-bottom: 20px;
}

.search-input {
  flex: 1;
  padding: 8px 12px;
  border: 1px solid var(--border-color);
  border-radius: 6px;
  background: var(--bg-primary);
  color: var(--text-primary);
}

.tag-filter {
  padding: 8px 12px;
  border: 1px solid var(--border-color);
  border-radius: 6px;
  background: var(--bg-primary);
  color: var(--text-primary);
}

.refresh-btn {
  padding: 8px 16px;
  background: var(--color-primary);
  color: white;
  border: none;
  border-radius: 6px;
  cursor: pointer;
}

.refresh-btn:disabled {
  opacity: 0.5;
  cursor: not-allowed;
}

.error-message {
  background: rgba(239, 68, 68, 0.1);
  color: #ef4444;
  padding: 12px;
  border-radius: 6px;
  margin-bottom: 16px;
}

.skills-list {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(300px, 1fr));
  gap: 16px;
}

.skill-card {
  background: var(--bg-secondary);
  border-radius: 8px;
  padding: 16px;
  cursor: pointer;
  transition: transform 0.2s, box-shadow 0.2s;
}

.skill-card:hover {
  transform: translateY(-2px);
  box-shadow: 0 4px 12px rgba(0, 0, 0, 0.1);
}

.skill-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 8px;
}

.skill-name {
  font-weight: 600;
  font-size: 16px;
}

.risk-badge {
  padding: 2px 8px;
  border-radius: 4px;
  font-size: 12px;
  font-weight: 500;
}

.skill-id {
  font-family: monospace;
  font-size: 12px;
  color: var(--text-secondary);
  margin-bottom: 8px;
}

.skill-desc {
  font-size: 14px;
  color: var(--text-secondary);
  margin-bottom: 12px;
}

.skill-tags {
  display: flex;
  flex-wrap: wrap;
  gap: 4px;
}

.tag {
  background: var(--bg-tertiary);
  padding: 2px 8px;
  border-radius: 4px;
  font-size: 12px;
}

.empty-state {
  text-align: center;
  padding: 40px;
  color: var(--text-secondary);
}

/* 风险等级颜色 */
.text-green-500 {
  background: rgba(34, 197, 94, 0.2);
  color: #22c55e;
}

.text-blue-500 {
  background: rgba(59, 130, 246, 0.2);
  color: #3b82f6;
}

.text-yellow-500 {
  background: rgba(234, 179, 8, 0.2);
  color: #eab308;
}

.text-red-500 {
  background: rgba(239, 68, 68, 0.2);
  color: #ef4444;
}

/* 弹窗样式 */
.modal-overlay {
  position: fixed;
  inset: 0;
  background: rgba(0, 0, 0, 0.5);
  display: flex;
  justify-content: center;
  align-items: center;
  z-index: 1000;
}

.modal-content {
  background: var(--bg-primary);
  border-radius: 12px;
  width: 90%;
  max-width: 700px;
  max-height: 80vh;
  overflow: hidden;
  display: flex;
  flex-direction: column;
}

.modal-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 16px 20px;
  border-bottom: 1px solid var(--border-color);
}

.modal-header h2 {
  margin: 0;
  font-size: 20px;
}

.close-btn {
  background: none;
  border: none;
  font-size: 24px;
  cursor: pointer;
  color: var(--text-secondary);
}

.modal-body {
  padding: 20px;
  overflow-y: auto;
}

.detail-section {
  margin-bottom: 24px;
}

.detail-section h3 {
  font-size: 14px;
  text-transform: uppercase;
  color: var(--text-secondary);
  margin-bottom: 12px;
}

.detail-grid {
  display: grid;
  grid-template-columns: repeat(2, 1fr);
  gap: 12px;
}

.detail-item {
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.detail-item label {
  font-size: 12px;
  color: var(--text-secondary);
}

.alias-list {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}

.alias {
  background: var(--bg-secondary);
  padding: 4px 12px;
  border-radius: 16px;
  font-size: 14px;
}

.code-block {
  background: var(--bg-secondary);
  padding: 12px;
  border-radius: 6px;
  overflow-x: auto;
  font-family: monospace;
  font-size: 12px;
}

.example-item {
  background: var(--bg-secondary);
  padding: 12px;
  border-radius: 6px;
  margin-bottom: 8px;
}

.example-input {
  margin-bottom: 8px;
}

.example-args code {
  display: block;
  margin-top: 4px;
  padding: 8px;
  background: var(--bg-tertiary);
  border-radius: 4px;
}

.capabilities {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}

.capability {
  background: rgba(59, 130, 246, 0.2);
  color: #3b82f6;
  padding: 4px 12px;
  border-radius: 16px;
  font-size: 12px;
}
</style>

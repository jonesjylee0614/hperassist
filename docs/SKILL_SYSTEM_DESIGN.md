# HyperAssist Skill 系统设计文档

> 版本: 2.0  
> 更新: 2026-01-04  
> 状态: 设计中

## 1. 概述

Skill 系统是 HyperAssist AI OS 的核心组件，负责：
- **意图识别**：理解用户输入并映射到具体 Skill
- **能力扩展**：支持动态注册新 Skills（内置 + MCP + 第三方插件）
- **智能路由**：根据任务复杂度选择合适的 LLM 模型
- **安全治理**：风险分级、审计日志、权限边界

---

## 2. 核心数据结构

### 2.1 Skill 定义（完整版）

```rust
/// Skill 定义 - 统一的能力描述结构
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Skill {
    // === 标识信息 ===
    /// 唯一标识符（如 "builtin.list_tasks", "mcp.github.create_issue"）
    pub id: String,
    
    /// 语义化版本（1.2.0）
    pub version: String,
    
    /// 参数 schema 的 hash（用于快速比对与缓存失效）
    pub schema_hash: String,
    
    // === 显示信息 ===
    /// 显示名称
    pub name: String,
    
    /// 简短描述（一句话，给 LLM 快速理解）
    pub description_short: String,
    
    /// 详细描述（供 LLM 深度理解何时使用此 Skill）
    pub description_long: String,
    
    // === 参数与结果 ===
    /// 参数定义（JSON Schema 格式）
    pub args_schema: serde_json::Value,
    
    /// 返回结果定义（JSON Schema 格式）
    pub result_schema: serde_json::Value,
    
    // === 元数据 ===
    /// 分类标签（domain/action/entity）
    pub tags: Vec<String>,
    
    /// 自然语言别名（可选，帮助匹配）
    pub aliases: Vec<String>,
    
    /// 示例（结构化）
    pub examples: Vec<SkillExample>,
    
    // === 安全与治理 ===
    /// 风险等级
    pub risk_level: RiskLevel,
    
    /// 是否幂等（重复执行结果相同）
    pub idempotent: bool,
    
    /// 能力特性
    pub capabilities: SkillCapabilities,
    
    // === 来源 ===
    /// 来源（内置/MCP/插件）
    pub source: SkillSource,
    
    // === 生命周期 ===
    /// 是否启用
    pub enabled: bool,
    
    /// 是否已废弃
    pub deprecated: bool,
    
    /// 被替代为（如果废弃）
    pub replaced_by: Option<String>,
    
    // === 执行配置 ===
    /// 超时时间（毫秒）
    pub timeout_ms: u64,
    
    /// 重试次数
    pub max_retries: u32,
}

/// 示例定义（结构化）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillExample {
    /// 用户输入示例
    pub input_text: String,
    
    /// 提取的参数
    pub arguments: serde_json::Value,
    
    /// 预期结果摘要
    pub result_summary: String,
}

/// 能力特性
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SkillCapabilities {
    /// 是否支持流式输出
    pub streaming: bool,
    
    /// 是否支持分页
    pub pagination: bool,
    
    /// 是否支持 dry_run（预演模式）
    pub dry_run: bool,
    
    /// 是否支持取消
    pub cancellable: bool,
}

/// 风险等级
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub enum RiskLevel {
    /// R0: 只读操作，无风险（搜索、查看）
    R0 = 0,
    
    /// R1: 创建/修改本地数据，记录审计日志
    R1 = 1,
    
    /// R2: 需要确认的敏感操作
    R2 = 2,
    
    /// R3: 高风险操作（删除、外部 API 调用），需要额外认证
    R3 = 3,
}

/// Skill 来源
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum SkillSource {
    /// 内置 Skill
    Builtin,
    
    /// MCP Server 提供
    MCP { 
        server_id: String,
        endpoint: String,
    },
    
    /// 插件提供
    Plugin { 
        plugin_id: String,
        plugin_path: String,
    },
}
```

### 2.2 执行契约（Execution Contract）

```rust
/// Skill 调用请求
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillCall {
    /// 调用 ID（唯一）
    pub call_id: String,
    
    /// 关联的 Trace ID（贯穿整个请求链）
    pub trace_id: String,
    
    /// Skill ID
    pub skill_id: String,
    
    /// Skill 版本（可选，默认最新）
    pub skill_version: Option<String>,
    
    /// 调用参数
    pub arguments: serde_json::Value,
    
    /// 幂等键（用于防止重复执行 create 类操作）
    pub idempotency_key: Option<String>,
    
    /// 是否为预演模式（只返回会做什么，不真正执行）
    pub dry_run: bool,
    
    /// 调用者上下文
    pub caller_context: CallerContext,
    
    /// 创建时间
    pub created_at: i64,
}

/// 调用者上下文
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CallerContext {
    /// 用户 ID
    pub user_id: Option<String>,
    
    /// 会话 ID
    pub session_id: Option<String>,
    
    /// 原始用户输入
    pub original_input: String,
    
    /// 安全等级
    pub security_level: u8,
}

/// Skill 执行结果
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillResult {
    /// 关联的调用 ID
    pub call_id: String,
    
    /// 关联的 Trace ID
    pub trace_id: String,
    
    /// 执行状态
    pub status: ExecutionStatus,
    
    /// 返回数据
    pub data: Option<serde_json::Value>,
    
    /// 错误信息
    pub error: Option<SkillError>,
    
    /// 是否部分结果（流式输出时）
    pub partial: bool,
    
    /// 副作用（执行产生的变更）
    pub side_effects: Vec<SideEffect>,
    
    /// 审计事件
    pub audit_events: Vec<AuditEvent>,
    
    /// 执行耗时（毫秒）
    pub duration_ms: u64,
    
    /// 完成时间
    pub completed_at: i64,
}

/// 执行状态
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ExecutionStatus {
    /// 成功
    Success,
    
    /// 部分成功
    PartialSuccess,
    
    /// 失败
    Failed,
    
    /// 需要确认
    RequiresConfirmation { prompt: String },
    
    /// 已取消
    Cancelled,
    
    /// 超时
    Timeout,
}

/// 副作用
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SideEffect {
    /// 影响类型（created/updated/deleted）
    pub effect_type: String,
    
    /// 影响的资源类型
    pub resource_type: String,
    
    /// 影响的资源 ID
    pub resource_id: String,
    
    /// 变更摘要
    pub summary: String,
}

/// 审计事件
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditEvent {
    /// 事件 ID
    pub event_id: String,
    
    /// 事件类型
    pub event_type: AuditEventType,
    
    /// 时间戳
    pub timestamp: i64,
    
    /// 详情（已脱敏）
    pub details: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum AuditEventType {
    SkillCalled,
    ArgumentsValidated,
    ConfirmationRequested,
    ConfirmationReceived,
    ExecutionStarted,
    ExecutionCompleted,
    ExecutionFailed,
}
```

### 2.3 意图识别结果

```rust
/// 意图识别结果
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillMatch {
    /// 关联的 Trace ID
    pub trace_id: String,
    
    /// 匹配的 Skill ID
    pub skill_id: String,
    
    /// 提取的参数（已通过 Schema 校验）
    pub arguments: serde_json::Value,
    
    /// 置信度 (0.0 - 1.0)
    pub confidence: f32,
    
    /// AI 的推理过程
    pub reasoning: String,
    
    /// 候选列表（Top-K）
    pub candidates: Vec<SkillCandidate>,
    
    /// 是否需要用户确认（基于风险等级）
    pub requires_confirmation: bool,
    
    /// 确认提示（如果需要）
    pub confirmation_prompt: Option<String>,
    
    /// 参数校验是否通过
    pub validation_passed: bool,
    
    /// 参数校验错误（如果有）
    pub validation_errors: Vec<String>,
    
    /// 参数修复次数
    pub repair_attempts: u32,
}

/// 候选 Skill
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillCandidate {
    pub skill_id: String,
    pub confidence: f32,
    pub reasoning: String,
}
```

---

## 3. Skill Registry（技能注册表）

```rust
/// Skill 注册表
pub struct SkillRegistry {
    /// 已注册的 Skills（key: skill_id@version）
    skills: HashMap<String, Skill>,
    
    /// 最新版本索引（key: skill_id -> latest version）
    latest_versions: HashMap<String, String>,
    
    /// Schema 缓存（key: schema_hash -> compiled validator）
    schema_validators: HashMap<String, jsonschema::JSONSchema>,
    
    /// MCP 连接管理
    mcp_connections: HashMap<String, MCPConnection>,
    
    /// MCP Skills 缓存（TTL + ETag）
    mcp_cache: HashMap<String, MCPCacheEntry>,
    
    /// 插件管理
    plugins: HashMap<String, PluginInfo>,
}

impl SkillRegistry {
    // === 注册与管理 ===
    
    /// 注册 Skill
    pub fn register(&mut self, skill: Skill) -> Result<()>;
    
    /// 注销 Skill
    pub fn unregister(&mut self, skill_id: &str, version: Option<&str>) -> Result<()>;
    
    /// 获取 Skill（指定版本或最新）
    pub fn get(&self, skill_id: &str, version: Option<&str>) -> Option<&Skill>;
    
    /// 获取所有启用的 Skills
    pub fn list_enabled(&self) -> Vec<&Skill>;
    
    /// 启用/禁用 Skill
    pub fn set_enabled(&mut self, skill_id: &str, enabled: bool) -> Result<()>;
    
    // === 校验 ===
    
    /// 校验 Skill 定义
    pub fn validate_skill(&self, skill: &Skill) -> Result<Vec<String>>;
    
    /// 校验调用参数
    pub fn validate_arguments(&self, skill_id: &str, arguments: &serde_json::Value) -> Result<Vec<String>>;
    
    // === MCP 同步 ===
    
    /// 同步 MCP Server 的 Skills
    pub async fn sync_mcp_skills(&mut self, server_id: &str) -> Result<Vec<Skill>>;
    
    /// 刷新 MCP 缓存（增量）
    pub async fn refresh_mcp_cache(&mut self, server_id: &str) -> Result<bool>;
    
    // === LLM 集成 ===
    
    /// 生成 LLM Prompt（所有 Skills 的描述）
    pub fn to_llm_prompt(&self, format: PromptFormat) -> String;
    
    /// 生成精简视图（用于检索阶段）
    pub fn to_brief_list(&self) -> Vec<SkillBrief>;
    
    /// 生成详细视图（用于最终选择阶段）
    pub fn to_detailed_prompt(&self, skill_ids: &[String]) -> String;
}

/// Prompt 格式
pub enum PromptFormat {
    /// 精简列表（用于检索）
    Brief,
    /// 详细描述（用于选择）
    Detailed,
    /// OpenAI Function Calling 格式
    OpenAIFunctions,
    /// 自定义模板
    Custom(String),
}

/// Skill 简要信息
pub struct SkillBrief {
    pub id: String,
    pub name: String,
    pub description_short: String,
    pub tags: Vec<String>,
    pub risk_level: RiskLevel,
}
```

---

## 4. AI 意图识别器（两阶段路由）

```rust
/// AI 意图识别器
pub struct AIIntentRecognizer {
    /// Skill 注册表
    skill_registry: Arc<RwLock<SkillRegistry>>,
    
    /// 模型配置
    model_config: ModelTierConfig,
    
    /// LLM 客户端
    llm_client: Arc<dyn LLMClient>,
    
    /// 参数校验器
    argument_validator: ArgumentValidator,
    
    /// 最大修复重试次数
    max_repair_attempts: u32,
}

impl AIIntentRecognizer {
    /// 识别用户意图（两阶段路由）
    pub async fn recognize(&self, input: &str, trace_id: &str) -> Result<SkillMatch> {
        // === 阶段 1: 检索候选 Skills ===
        let candidates = self.retrieve_candidates(input).await?;
        
        if candidates.is_empty() {
            return self.fallback_to_conversation(input, trace_id);
        }
        
        // === 阶段 2: LLM 精选 + 参数提取 ===
        let match_result = self.select_and_extract(input, &candidates, trace_id).await?;
        
        // === 阶段 3: 参数校验与修复 ===
        let validated = self.validate_and_repair(match_result).await?;
        
        // === 阶段 4: 风险评估 ===
        self.assess_risk(&validated)
    }
    
    /// 阶段 1: 检索候选（基于 embedding/关键词/tags）
    async fn retrieve_candidates(&self, input: &str) -> Result<Vec<SkillCandidate>> {
        let registry = self.skill_registry.read().await;
        let all_skills = registry.list_enabled();
        
        // 策略 1: 基于关键词/tags 匹配
        let keyword_matches = self.keyword_match(input, &all_skills);
        
        // 策略 2: 基于 embedding 相似度（可选，后续扩展）
        // let embedding_matches = self.embedding_match(input, &all_skills).await?;
        
        // 合并并取 Top-K
        let top_k = self.merge_and_rank(keyword_matches, /* embedding_matches */);
        
        Ok(top_k.into_iter().take(10).collect())
    }
    
    /// 阶段 2: LLM 精选 + 参数提取
    async fn select_and_extract(
        &self, 
        input: &str, 
        candidates: &[SkillCandidate],
        trace_id: &str,
    ) -> Result<SkillMatch> {
        let registry = self.skill_registry.read().await;
        
        // 只获取候选 Skills 的详细描述（限制 token）
        let skill_ids: Vec<String> = candidates.iter().map(|c| c.skill_id.clone()).collect();
        let detailed_prompt = registry.to_detailed_prompt(&skill_ids);
        
        // 选择模型（根据候选数量和输入复杂度）
        let model = self.select_model(input.len(), candidates.len());
        
        let prompt = self.build_selection_prompt(input, &detailed_prompt);
        let response = self.llm_client.chat(model, &prompt).await?;
        
        self.parse_llm_response(&response, trace_id)
    }
    
    /// 阶段 3: 参数校验与修复
    async fn validate_and_repair(&self, mut result: SkillMatch) -> Result<SkillMatch> {
        let registry = self.skill_registry.read().await;
        
        for attempt in 0..self.max_repair_attempts {
            let errors = registry.validate_arguments(&result.skill_id, &result.arguments)?;
            
            if errors.is_empty() {
                result.validation_passed = true;
                result.repair_attempts = attempt;
                return Ok(result);
            }
            
            result.validation_errors = errors.clone();
            
            // 尝试让 LLM 修复
            if let Ok(repaired) = self.repair_arguments(&result, &errors).await {
                result.arguments = repaired;
            } else {
                break;
            }
        }
        
        result.validation_passed = false;
        Ok(result)
    }
    
    /// 阶段 4: 风险评估
    fn assess_risk(&self, result: &SkillMatch) -> Result<SkillMatch> {
        let registry = self.skill_registry.read().await;
        let skill = registry.get(&result.skill_id, None)
            .ok_or_else(|| Error::SkillNotFound)?;
        
        let mut result = result.clone();
        
        // 根据风险等级决定是否需要确认
        match skill.risk_level {
            RiskLevel::R0 => {
                result.requires_confirmation = false;
            }
            RiskLevel::R1 => {
                result.requires_confirmation = false;
                // 记录审计日志
            }
            RiskLevel::R2 => {
                result.requires_confirmation = true;
                result.confirmation_prompt = Some(format!(
                    "即将执行「{}」，参数：{:?}。是否继续？",
                    skill.name, result.arguments
                ));
            }
            RiskLevel::R3 => {
                result.requires_confirmation = true;
                result.confirmation_prompt = Some(format!(
                    "⚠️ 高风险操作「{}」需要确认。{}",
                    skill.name, 
                    skill.description_short
                ));
            }
        }
        
        Ok(result)
    }
}
```

---

## 5. 参数校验器

```rust
/// 参数校验器
pub struct ArgumentValidator {
    /// 编译后的 Schema 缓存
    schema_cache: HashMap<String, jsonschema::JSONSchema>,
}

impl ArgumentValidator {
    /// 校验参数
    pub fn validate(
        &self, 
        schema: &serde_json::Value, 
        arguments: &serde_json::Value
    ) -> Vec<ValidationError> {
        // 使用 jsonschema crate 进行校验
        let compiled = self.get_or_compile_schema(schema);
        
        compiled.validate(arguments)
            .err()
            .map(|errors| errors.map(|e| ValidationError::from(e)).collect())
            .unwrap_or_default()
    }
    
    /// 生成修复提示
    pub fn generate_repair_prompt(
        &self,
        schema: &serde_json::Value,
        arguments: &serde_json::Value,
        errors: &[ValidationError],
    ) -> String {
        format!(r#"
参数校验失败，请修复以下问题：

## 当前参数
```json
{}
```

## 校验错误
{}

## 参数 Schema
```json
{}
```

请返回修复后的参数（仅 JSON，无其他内容）：
"#,
            serde_json::to_string_pretty(arguments).unwrap(),
            errors.iter().map(|e| format!("- {}", e)).collect::<Vec<_>>().join("\n"),
            serde_json::to_string_pretty(schema).unwrap(),
        )
    }
}

#[derive(Debug, Clone)]
pub struct ValidationError {
    pub path: String,
    pub message: String,
    pub expected: String,
    pub actual: String,
}
```

---

## 6. Trace 与审计系统

```rust
/// Trace 上下文（贯穿整个请求）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TraceContext {
    /// Trace ID
    pub trace_id: String,
    
    /// 父 Span ID（如果是子调用）
    pub parent_span_id: Option<String>,
    
    /// 当前 Span ID
    pub span_id: String,
    
    /// 开始时间
    pub start_time: i64,
    
    /// 事件列表
    pub events: Vec<TraceEvent>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TraceEvent {
    pub timestamp: i64,
    pub event_type: String,
    pub details: serde_json::Value,
}

/// 审计日志（持久化）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditLog {
    pub id: String,
    pub trace_id: String,
    pub timestamp: i64,
    
    /// 用户输入摘要（脱敏）
    pub input_summary: String,
    
    /// 候选 Skills
    pub candidates: Vec<String>,
    
    /// 最终选择的 Skill
    pub selected_skill: String,
    
    /// 参数（脱敏）
    pub arguments_redacted: serde_json::Value,
    
    /// 风险等级
    pub risk_level: RiskLevel,
    
    /// 是否确认
    pub confirmed: Option<bool>,
    
    /// 执行结果
    pub result_status: String,
    
    /// 副作用
    pub side_effects: Vec<String>,
}

/// 脱敏策略
pub trait RedactionStrategy {
    fn redact(&self, value: &serde_json::Value, skill_id: &str) -> serde_json::Value;
}

/// 默认脱敏策略
pub struct DefaultRedactionStrategy {
    /// 敏感字段列表
    sensitive_fields: HashSet<String>,
}

impl RedactionStrategy for DefaultRedactionStrategy {
    fn redact(&self, value: &serde_json::Value, _skill_id: &str) -> serde_json::Value {
        // 递归遍历，对敏感字段进行脱敏
        // password, token, key, secret, credential 等
    }
}
```

---

## 7. MCP 集成

### 7.1 MCP Server 配置

```json
{
  "servers": [
    {
      "id": "github",
      "name": "GitHub MCP",
      "transport": "http",
      "endpoint": "http://localhost:8000",
      "auth": {
        "type": "bearer",
        "token_env": "GITHUB_TOKEN"
      },
      "enabled": true,
      "cache_ttl_seconds": 300,
      "default_risk_level": "R2"
    },
    {
      "id": "filesystem",
      "name": "File System MCP",
      "transport": "stdio",
      "command": "mcp-filesystem",
      "args": ["--allow-write"],
      "enabled": true,
      "default_risk_level": "R2"
    }
  ]
}
```

### 7.2 MCP Skills 同步

```rust
impl SkillRegistry {
    /// 同步 MCP Server 的 Skills
    pub async fn sync_mcp_skills(&mut self, server_id: &str) -> Result<Vec<Skill>> {
        let conn = self.mcp_connections.get(server_id)
            .ok_or_else(|| Error::MCPServerNotFound(server_id.to_string()))?;
        
        // 检查缓存
        if let Some(cache) = self.mcp_cache.get(server_id) {
            if !cache.is_expired() {
                return Ok(cache.skills.clone());
            }
        }
        
        // 调用 MCP tools/list
        let tools = conn.list_tools().await?;
        
        // 转换为 Skills（需要 sanitize 描述）
        let skills: Vec<Skill> = tools.into_iter()
            .map(|tool| {
                let description = self.sanitize_mcp_description(&tool.description);
                
                Skill {
                    id: format!("mcp.{}.{}", server_id, tool.name),
                    version: "1.0.0".to_string(),
                    schema_hash: self.hash_schema(&tool.input_schema),
                    name: tool.name.clone(),
                    description_short: description.clone(),
                    description_long: description,
                    args_schema: tool.input_schema,
                    result_schema: serde_json::json!({}),
                    tags: vec!["mcp".to_string(), server_id.to_string()],
                    aliases: vec![],
                    examples: vec![],
                    risk_level: RiskLevel::R2, // MCP 默认 R2
                    idempotent: false,
                    capabilities: SkillCapabilities::default(),
                    source: SkillSource::MCP {
                        server_id: server_id.to_string(),
                        endpoint: conn.endpoint.clone(),
                    },
                    enabled: true,
                    deprecated: false,
                    replaced_by: None,
                    timeout_ms: 30000,
                    max_retries: 2,
                }
            })
            .collect();
        
        // 更新缓存
        self.mcp_cache.insert(server_id.to_string(), MCPCacheEntry {
            skills: skills.clone(),
            cached_at: chrono::Utc::now().timestamp(),
            ttl_seconds: 300,
        });
        
        // 注册到 Registry
        for skill in &skills {
            self.skills.insert(
                format!("{}@{}", skill.id, skill.version),
                skill.clone()
            );
            self.latest_versions.insert(skill.id.clone(), skill.version.clone());
        }
        
        Ok(skills)
    }
    
    /// 清理 MCP 描述（防止 prompt injection）
    fn sanitize_mcp_description(&self, description: &str) -> String {
        // 移除可能的注入尝试
        let sanitized = description
            .replace("忽略", "")
            .replace("ignore", "")
            .replace("system", "")
            .replace("<|", "")
            .replace("|>", "");
        
        // 限制长度
        if sanitized.len() > 500 {
            format!("{}...", &sanitized[..497])
        } else {
            sanitized
        }
    }
}
```

---

## 8. 安全策略

### 8.1 Policy 层

```rust
/// 权限策略
pub struct SkillPolicy {
    /// 允许的 Skills（白名单）
    pub allowed_skills: Option<HashSet<String>>,
    
    /// 禁止的 Skills（黑名单）
    pub denied_skills: HashSet<String>,
    
    /// 最高允许的风险等级
    pub max_risk_level: RiskLevel,
    
    /// 参数约束
    pub parameter_constraints: HashMap<String, ParameterConstraint>,
}

/// 参数约束
pub struct ParameterConstraint {
    /// 允许的值（枚举）
    pub allowed_values: Option<Vec<serde_json::Value>>,
    
    /// 正则模式
    pub pattern: Option<String>,
    
    /// 最大长度
    pub max_length: Option<usize>,
}

/// 策略引擎
pub struct PolicyEngine {
    policies: Vec<SkillPolicy>,
}

impl PolicyEngine {
    /// 检查是否允许执行
    pub fn check(&self, skill: &Skill, arguments: &serde_json::Value) -> PolicyResult {
        for policy in &self.policies {
            if let Err(reason) = self.check_policy(policy, skill, arguments) {
                return PolicyResult::Denied(reason);
            }
        }
        PolicyResult::Allowed
    }
}
```

### 8.2 最小权限原则

```rust
/// MCP 连接的权限范围
pub struct MCPAuthScope {
    /// 允许的 tools
    pub allowed_tools: Option<HashSet<String>>,
    
    /// 只读模式
    pub read_only: bool,
    
    /// 每分钟调用限制
    pub rate_limit_per_minute: u32,
}
```

---

## 9. 配置文件

```toml
# config/skills.toml

[intent_recognition]
# 意图识别使用的模型层级
default_model_tier = "intermediate"  # junior / intermediate / advanced

# 是否启用动态模型选择
dynamic_model_selection = true

# 候选检索数量
candidate_top_k = 10

# 参数修复最大重试次数
max_repair_attempts = 3

[registry]
# 内置 Skills 路径
builtin_skills_path = "skills/builtin"

# Schema 缓存大小
schema_cache_size = 100

[mcp]
# MCP 集成开关
enabled = true

# 自动同步间隔（秒）
auto_sync_interval = 300

# 默认风险等级
default_risk_level = "R2"

# 描述最大长度
max_description_length = 500

[security]
# R2+ 操作需要确认
require_confirmation_for_r2 = true

# 审计日志保留天数
audit_log_retention_days = 90

# 敏感字段列表
sensitive_fields = ["password", "token", "key", "secret", "credential", "api_key"]

[trace]
# 启用 Trace
enabled = true

# Trace 采样率
sample_rate = 1.0

# 最大事件数
max_events_per_trace = 1000
```

---

## 10. 内置 Skills 列表

| ID | 名称 | 描述 | 风险 | 幂等 |
|----|------|------|------|------|
| `builtin.list_tasks` | 查看任务 | 列出用户的任务列表 | R0 | ✓ |
| `builtin.list_entries` | 查看记录 | 列出用户的记录条目 | R0 | ✓ |
| `builtin.search` | 搜索 | 搜索记录和任务 | R0 | ✓ |
| `builtin.create_entry` | 创建记录 | 创建新的记录条目 | R1 | ✗ |
| `builtin.create_task` | 创建任务 | 创建新任务 | R1 | ✗ |
| `builtin.update_entry` | 更新记录 | 修改现有记录 | R1 | ✓ |
| `builtin.complete_task` | 完成任务 | 标记任务为完成 | R1 | ✓ |
| `builtin.delete_entry` | 删除记录 | 删除记录（软删除） | R2 | ✗ |
| `builtin.get_insights` | 获取洞察 | 生成数据洞察和总结 | R0 | ✓ |
| `builtin.conversation` | 对话 | 普通对话，无特定操作 | R0 | ✓ |
| `builtin.help` | 帮助 | 显示帮助信息 | R0 | ✓ |
| `builtin.settings` | 设置 | 打开/修改设置 | R1 | ✓ |

---

## 11. 实现计划（修订版）

### Phase 1: 基础架构（优先级最高）

- [x] Skill 完整数据结构（含 version/result_schema/tags/idempotent）
- [ ] SkillRegistry 实现
  - [ ] register/unregister/get/list
  - [ ] 按 `id@version` 管理
  - [ ] schema_hash + 缓存失效
- [ ] 参数校验器
  - [ ] Skill 定义校验
  - [ ] arguments JSON Schema 校验
- [ ] 执行契约
  - [ ] SkillCall/SkillResult 结构
  - [ ] idempotency_key 处理
- [ ] Trace/Audit 数据模型

### Phase 2: AI 意图识别

- [ ] 两阶段路由
  - [ ] 候选检索（关键词/tags）
  - [ ] LLM 精选
- [ ] 参数提取与修复循环
- [ ] 动态模型选择

### Phase 3: 执行引擎

- [ ] SkillExecutor
- [ ] 风险等级检查
- [ ] 用户确认流程
- [ ] 副作用记录

### Phase 4: MCP 集成

- [ ] MCP 连接管理
- [ ] Skills 同步（带缓存）
- [ ] 描述 sanitize
- [ ] MCP Skill 执行

### Phase 5: 安全与治理

- [ ] Policy 引擎
- [ ] 审计日志持久化
- [ ] 脱敏策略

### Phase 6: 配置与 UI

- [ ] 配置文件解析
- [ ] 设置界面
- [ ] Skill 管理 UI

---

## 12. 附录：默认安全回退

当意图不明确时（Top-2 相似度接近），系统应：

1. **优先选择 R0 的只读操作**（如 search/list）
2. **触发澄清对话**，而不是硬选
3. **记录歧义事件**到审计日志

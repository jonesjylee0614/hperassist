//! Skill 系统核心类型定义
//!
//! 根据 SKILL_SYSTEM_DESIGN.md 设计文档实现

use serde::{Deserialize, Serialize};

// ============================================================================
// Skill 定义
// ============================================================================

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

    /// 是否有副作用（创建/修改/删除数据）
    /// 用于副作用门控：当用户输入有查询信号时，阻止有副作用的技能执行
    pub side_effect: bool,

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

impl Skill {
    /// 创建新的 Skill 构建器
    pub fn builder(id: impl Into<String>, name: impl Into<String>) -> SkillBuilder {
        SkillBuilder::new(id, name)
    }

    /// 获取完整的版本化 ID（id@version）
    pub fn versioned_id(&self) -> String {
        format!("{}@{}", self.id, self.version)
    }

    /// 检查 Skill 是否可用
    pub fn is_available(&self) -> bool {
        self.enabled && !self.deprecated
    }
}

/// Skill 构建器
#[derive(Debug, Clone)]
pub struct SkillBuilder {
    skill: Skill,
}

impl SkillBuilder {
    pub fn new(id: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            skill: Skill {
                id: id.into(),
                version: "1.0.0".to_string(),
                schema_hash: String::new(),
                name: name.into(),
                description_short: String::new(),
                description_long: String::new(),
                args_schema: serde_json::json!({}),
                result_schema: serde_json::json!({}),
                tags: Vec::new(),
                aliases: Vec::new(),
                examples: Vec::new(),
                risk_level: RiskLevel::R0,
                idempotent: true,
                side_effect: false,
                capabilities: SkillCapabilities::default(),
                source: SkillSource::Builtin,
                enabled: true,
                deprecated: false,
                replaced_by: None,
                timeout_ms: 30000,
                max_retries: 2,
            },
        }
    }

    pub fn version(mut self, version: impl Into<String>) -> Self {
        self.skill.version = version.into();
        self
    }

    pub fn description_short(mut self, desc: impl Into<String>) -> Self {
        self.skill.description_short = desc.into();
        self
    }

    pub fn description_long(mut self, desc: impl Into<String>) -> Self {
        self.skill.description_long = desc.into();
        self
    }

    pub fn args_schema(mut self, schema: serde_json::Value) -> Self {
        self.skill.args_schema = schema;
        self
    }

    pub fn result_schema(mut self, schema: serde_json::Value) -> Self {
        self.skill.result_schema = schema;
        self
    }

    pub fn tags(mut self, tags: Vec<String>) -> Self {
        self.skill.tags = tags;
        self
    }

    pub fn aliases(mut self, aliases: Vec<String>) -> Self {
        self.skill.aliases = aliases;
        self
    }

    pub fn examples(mut self, examples: Vec<SkillExample>) -> Self {
        self.skill.examples = examples;
        self
    }

    pub fn risk_level(mut self, level: RiskLevel) -> Self {
        self.skill.risk_level = level;
        self
    }

    pub fn idempotent(mut self, idempotent: bool) -> Self {
        self.skill.idempotent = idempotent;
        self
    }

    pub fn side_effect(mut self, side_effect: bool) -> Self {
        self.skill.side_effect = side_effect;
        self
    }

    pub fn capabilities(mut self, capabilities: SkillCapabilities) -> Self {
        self.skill.capabilities = capabilities;
        self
    }

    pub fn source(mut self, source: SkillSource) -> Self {
        self.skill.source = source;
        self
    }

    pub fn timeout_ms(mut self, timeout: u64) -> Self {
        self.skill.timeout_ms = timeout;
        self
    }

    pub fn max_retries(mut self, retries: u32) -> Self {
        self.skill.max_retries = retries;
        self
    }

    pub fn build(mut self) -> Skill {
        // 计算 schema_hash
        self.skill.schema_hash = compute_schema_hash(&self.skill.args_schema);
        self.skill
    }
}

/// 计算 schema hash
fn compute_schema_hash(schema: &serde_json::Value) -> String {
    use sha2::{Sha256, Digest};
    let json_str = serde_json::to_string(schema).unwrap_or_default();
    let mut hasher = Sha256::new();
    hasher.update(json_str.as_bytes());
    let result = hasher.finalize();
    hex::encode(&result[..8]) // 取前 8 字节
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

impl SkillExample {
    pub fn new(
        input_text: impl Into<String>,
        arguments: serde_json::Value,
        result_summary: impl Into<String>,
    ) -> Self {
        Self {
            input_text: input_text.into(),
            arguments,
            result_summary: result_summary.into(),
        }
    }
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
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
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

impl Default for RiskLevel {
    fn default() -> Self {
        Self::R0
    }
}

impl std::fmt::Display for RiskLevel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RiskLevel::R0 => write!(f, "R0 (只读)"),
            RiskLevel::R1 => write!(f, "R1 (本地写入)"),
            RiskLevel::R2 => write!(f, "R2 (需确认)"),
            RiskLevel::R3 => write!(f, "R3 (高风险)"),
        }
    }
}

/// Skill 来源
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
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

impl Default for SkillSource {
    fn default() -> Self {
        Self::Builtin
    }
}

// ============================================================================
// 执行契约
// ============================================================================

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

impl SkillCall {
    /// 创建新的 SkillCall
    pub fn new(skill_id: impl Into<String>, arguments: serde_json::Value) -> Self {
        let now = chrono::Utc::now().timestamp_millis();
        Self {
            call_id: uuid::Uuid::new_v4().to_string(),
            trace_id: uuid::Uuid::new_v4().to_string(),
            skill_id: skill_id.into(),
            skill_version: None,
            arguments,
            idempotency_key: None,
            dry_run: false,
            caller_context: CallerContext::default(),
            created_at: now,
        }
    }

    /// 设置 Trace ID
    pub fn with_trace_id(mut self, trace_id: impl Into<String>) -> Self {
        self.trace_id = trace_id.into();
        self
    }

    /// 设置版本
    pub fn with_version(mut self, version: impl Into<String>) -> Self {
        self.skill_version = Some(version.into());
        self
    }

    /// 设置幂等键
    pub fn with_idempotency_key(mut self, key: impl Into<String>) -> Self {
        self.idempotency_key = Some(key.into());
        self
    }

    /// 设置为预演模式
    pub fn with_dry_run(mut self, dry_run: bool) -> Self {
        self.dry_run = dry_run;
        self
    }

    /// 设置调用者上下文
    pub fn with_context(mut self, context: CallerContext) -> Self {
        self.caller_context = context;
        self
    }
}

/// 调用者上下文
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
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

impl CallerContext {
    pub fn new(original_input: impl Into<String>) -> Self {
        Self {
            user_id: None,
            session_id: None,
            original_input: original_input.into(),
            security_level: 0,
        }
    }

    pub fn with_security_level(mut self, level: u8) -> Self {
        self.security_level = level;
        self
    }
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

impl SkillResult {
    /// 创建成功结果
    pub fn success(call_id: String, trace_id: String, data: serde_json::Value) -> Self {
        Self {
            call_id,
            trace_id,
            status: ExecutionStatus::Success,
            data: Some(data),
            error: None,
            partial: false,
            side_effects: Vec::new(),
            audit_events: Vec::new(),
            duration_ms: 0,
            completed_at: chrono::Utc::now().timestamp_millis(),
        }
    }

    /// 创建失败结果
    pub fn failed(call_id: String, trace_id: String, error: SkillError) -> Self {
        Self {
            call_id,
            trace_id,
            status: ExecutionStatus::Failed,
            data: None,
            error: Some(error),
            partial: false,
            side_effects: Vec::new(),
            audit_events: Vec::new(),
            duration_ms: 0,
            completed_at: chrono::Utc::now().timestamp_millis(),
        }
    }

    /// 创建需要确认的结果
    pub fn requires_confirmation(call_id: String, trace_id: String, prompt: String) -> Self {
        Self {
            call_id,
            trace_id,
            status: ExecutionStatus::RequiresConfirmation { prompt },
            data: None,
            error: None,
            partial: false,
            side_effects: Vec::new(),
            audit_events: Vec::new(),
            duration_ms: 0,
            completed_at: chrono::Utc::now().timestamp_millis(),
        }
    }

    /// 设置执行耗时
    pub fn with_duration(mut self, duration_ms: u64) -> Self {
        self.duration_ms = duration_ms;
        self
    }

    /// 添加副作用
    pub fn with_side_effect(mut self, effect: SideEffect) -> Self {
        self.side_effects.push(effect);
        self
    }

    /// 添加审计事件
    pub fn with_audit_event(mut self, event: AuditEvent) -> Self {
        self.audit_events.push(event);
        self
    }
}

/// 执行状态
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "snake_case")]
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

impl ExecutionStatus {
    pub fn is_success(&self) -> bool {
        matches!(self, Self::Success | Self::PartialSuccess)
    }

    pub fn is_terminal(&self) -> bool {
        !matches!(self, Self::RequiresConfirmation { .. })
    }
}

/// Skill 错误
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillError {
    /// 错误代码
    pub code: String,

    /// 错误消息
    pub message: String,

    /// 详细信息
    pub details: Option<serde_json::Value>,

    /// 是否可重试
    pub retryable: bool,
}

impl SkillError {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
            details: None,
            retryable: false,
        }
    }

    pub fn validation(message: impl Into<String>) -> Self {
        Self::new("VALIDATION_ERROR", message)
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new("NOT_FOUND", message)
    }

    pub fn permission_denied(message: impl Into<String>) -> Self {
        Self::new("PERMISSION_DENIED", message)
    }

    pub fn timeout(message: impl Into<String>) -> Self {
        Self::new("TIMEOUT", message).with_retryable(true)
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self::new("INTERNAL_ERROR", message)
    }

    pub fn with_details(mut self, details: serde_json::Value) -> Self {
        self.details = Some(details);
        self
    }

    pub fn with_retryable(mut self, retryable: bool) -> Self {
        self.retryable = retryable;
        self
    }
}

impl std::fmt::Display for SkillError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "[{}] {}", self.code, self.message)
    }
}

impl std::error::Error for SkillError {}

/// 副作用
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SideEffect {
    /// 影响类型（created/updated/deleted）
    pub effect_type: EffectType,

    /// 影响的资源类型
    pub resource_type: String,

    /// 影响的资源 ID
    pub resource_id: String,

    /// 变更摘要
    pub summary: String,

    /// 时间戳
    pub timestamp: i64,
}

impl SideEffect {
    pub fn created(resource_type: impl Into<String>, resource_id: impl Into<String>) -> Self {
        Self {
            effect_type: EffectType::Created,
            resource_type: resource_type.into(),
            resource_id: resource_id.into(),
            summary: String::new(),
            timestamp: chrono::Utc::now().timestamp_millis(),
        }
    }

    pub fn updated(resource_type: impl Into<String>, resource_id: impl Into<String>) -> Self {
        Self {
            effect_type: EffectType::Updated,
            resource_type: resource_type.into(),
            resource_id: resource_id.into(),
            summary: String::new(),
            timestamp: chrono::Utc::now().timestamp_millis(),
        }
    }

    pub fn deleted(resource_type: impl Into<String>, resource_id: impl Into<String>) -> Self {
        Self {
            effect_type: EffectType::Deleted,
            resource_type: resource_type.into(),
            resource_id: resource_id.into(),
            summary: String::new(),
            timestamp: chrono::Utc::now().timestamp_millis(),
        }
    }

    pub fn with_summary(mut self, summary: impl Into<String>) -> Self {
        self.summary = summary.into();
        self
    }
}

/// 影响类型
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum EffectType {
    Created,
    Updated,
    Deleted,
}

// ============================================================================
// 审计事件
// ============================================================================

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

impl AuditEvent {
    pub fn new(event_type: AuditEventType, details: serde_json::Value) -> Self {
        Self {
            event_id: uuid::Uuid::new_v4().to_string(),
            event_type,
            timestamp: chrono::Utc::now().timestamp_millis(),
            details,
        }
    }

    pub fn skill_called(skill_id: &str, arguments_redacted: serde_json::Value) -> Self {
        Self::new(
            AuditEventType::SkillCalled,
            serde_json::json!({
                "skill_id": skill_id,
                "arguments": arguments_redacted
            }),
        )
    }

    pub fn execution_completed(status: &ExecutionStatus, duration_ms: u64) -> Self {
        Self::new(
            AuditEventType::ExecutionCompleted,
            serde_json::json!({
                "status": status,
                "duration_ms": duration_ms
            }),
        )
    }
}

/// 审计事件类型
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AuditEventType {
    SkillCalled,
    ArgumentsValidated,
    ConfirmationRequested,
    ConfirmationReceived,
    ExecutionStarted,
    ExecutionCompleted,
    ExecutionFailed,
}

// ============================================================================
// 意图识别结果
// ============================================================================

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

impl SkillMatch {
    pub fn new(trace_id: String, skill_id: String, arguments: serde_json::Value) -> Self {
        Self {
            trace_id,
            skill_id,
            arguments,
            confidence: 0.0,
            reasoning: String::new(),
            candidates: Vec::new(),
            requires_confirmation: false,
            confirmation_prompt: None,
            validation_passed: false,
            validation_errors: Vec::new(),
            repair_attempts: 0,
        }
    }

    pub fn with_confidence(mut self, confidence: f32) -> Self {
        self.confidence = confidence.clamp(0.0, 1.0);
        self
    }

    pub fn with_reasoning(mut self, reasoning: impl Into<String>) -> Self {
        self.reasoning = reasoning.into();
        self
    }

    pub fn with_candidates(mut self, candidates: Vec<SkillCandidate>) -> Self {
        self.candidates = candidates;
        self
    }

    pub fn validated(mut self) -> Self {
        self.validation_passed = true;
        self
    }

    pub fn with_validation_errors(mut self, errors: Vec<String>) -> Self {
        self.validation_errors = errors;
        self.validation_passed = self.validation_errors.is_empty();
        self
    }
}

/// 候选 Skill
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillCandidate {
    pub skill_id: String,
    pub confidence: f32,
    pub reasoning: String,
}

impl SkillCandidate {
    pub fn new(skill_id: impl Into<String>, confidence: f32, reasoning: impl Into<String>) -> Self {
        Self {
            skill_id: skill_id.into(),
            confidence: confidence.clamp(0.0, 1.0),
            reasoning: reasoning.into(),
        }
    }
}

// ============================================================================
// Skill 简要信息（用于检索）
// ============================================================================

/// Skill 简要信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillBrief {
    pub id: String,
    pub name: String,
    pub description_short: String,
    pub tags: Vec<String>,
    pub risk_level: RiskLevel,
}

impl From<&Skill> for SkillBrief {
    fn from(skill: &Skill) -> Self {
        Self {
            id: skill.id.clone(),
            name: skill.name.clone(),
            description_short: skill.description_short.clone(),
            tags: skill.tags.clone(),
            risk_level: skill.risk_level,
        }
    }
}

// ============================================================================
// 验证错误
// ============================================================================

/// 参数校验错误
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValidationError {
    /// 错误路径（如 "items[0].name"）
    pub path: String,
    
    /// 错误消息
    pub message: String,
    
    /// 期望的值/类型
    pub expected: String,
    
    /// 实际的值/类型
    pub actual: String,
}

impl ValidationError {
    pub fn new(
        path: impl Into<String>,
        message: impl Into<String>,
        expected: impl Into<String>,
        actual: impl Into<String>,
    ) -> Self {
        Self {
            path: path.into(),
            message: message.into(),
            expected: expected.into(),
            actual: actual.into(),
        }
    }
}

impl std::fmt::Display for ValidationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {} (expected: {}, got: {})", 
            self.path, self.message, self.expected, self.actual)
    }
}

// ============================================================================
// 动态表单
// ============================================================================

/// 表单字段类型
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldType {
    Text,
    Textarea,
    Number,
    Date,
    Datetime,
    Select,
    Checkbox,
    Radio,
}

/// 选择选项
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SelectOption {
    pub value: String,
    pub label: String,
}

/// 表单字段
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FormField {
    pub name: String,
    pub label: String,
    pub field_type: FieldType,
    pub required: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub placeholder: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_value: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub options: Option<Vec<SelectOption>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pattern: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub help_text: Option<String>,
}

impl FormField {
    pub fn text(name: &str, label: &str) -> Self {
        Self {
            name: name.to_string(),
            label: label.to_string(),
            field_type: FieldType::Text,
            required: false,
            placeholder: None,
            default_value: None,
            options: None,
            min: None,
            max: None,
            pattern: None,
            help_text: None,
        }
    }

    pub fn textarea(name: &str, label: &str) -> Self {
        Self {
            name: name.to_string(),
            label: label.to_string(),
            field_type: FieldType::Textarea,
            required: false,
            placeholder: None,
            default_value: None,
            options: None,
            min: None,
            max: None,
            pattern: None,
            help_text: None,
        }
    }

    pub fn date(name: &str, label: &str) -> Self {
        Self {
            name: name.to_string(),
            label: label.to_string(),
            field_type: FieldType::Date,
            required: false,
            placeholder: None,
            default_value: None,
            options: None,
            min: None,
            max: None,
            pattern: None,
            help_text: None,
        }
    }

    pub fn select(name: &str, label: &str, options: Vec<SelectOption>) -> Self {
        Self {
            name: name.to_string(),
            label: label.to_string(),
            field_type: FieldType::Select,
            required: false,
            placeholder: None,
            default_value: None,
            options: Some(options),
            min: None,
            max: None,
            pattern: None,
            help_text: None,
        }
    }

    pub fn required(mut self) -> Self {
        self.required = true;
        self
    }

    pub fn placeholder(mut self, placeholder: &str) -> Self {
        self.placeholder = Some(placeholder.to_string());
        self
    }

    pub fn default_value(mut self, value: &str) -> Self {
        self.default_value = Some(value.to_string());
        self
    }

    pub fn help(mut self, text: &str) -> Self {
        self.help_text = Some(text.to_string());
        self
    }
}

/// 表单 Schema
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FormSchema {
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub fields: Vec<FormField>,
    pub submit_skill_id: String,
    pub submit_label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cancel_label: Option<String>,
}

impl FormSchema {
    pub fn new(title: &str, submit_skill_id: &str) -> Self {
        Self {
            title: title.to_string(),
            description: None,
            fields: Vec::new(),
            submit_skill_id: submit_skill_id.to_string(),
            submit_label: "提交".to_string(),
            cancel_label: Some("取消".to_string()),
        }
    }

    pub fn description(mut self, desc: &str) -> Self {
        self.description = Some(desc.to_string());
        self
    }

    pub fn field(mut self, field: FormField) -> Self {
        self.fields.push(field);
        self
    }

    pub fn submit_label(mut self, label: &str) -> Self {
        self.submit_label = label.to_string();
        self
    }
}

/// 表单动作（触发显示表单）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FormAction {
    /// 触发器（对应 suggestion 中的文本）
    pub trigger: String,
    /// 表单定义
    pub form_schema: FormSchema,
}

impl FormAction {
    pub fn new(trigger: &str, form_schema: FormSchema) -> Self {
        Self {
            trigger: trigger.to_string(),
            form_schema,
        }
    }
}

/// 创建任务的表单
pub fn create_task_form() -> FormSchema {
    FormSchema::new("创建新任务", "builtin.create_task")
        .description("填写任务信息")
        .field(FormField::text("title", "任务标题").required().placeholder("请输入任务标题"))
        .field(FormField::textarea("description", "任务描述").placeholder("可选的任务描述"))
        .field(FormField::date("due_date", "截止日期"))
        .field(FormField::select("priority", "优先级", vec![
            SelectOption { value: "0".to_string(), label: "低".to_string() },
            SelectOption { value: "1".to_string(), label: "中".to_string() },
            SelectOption { value: "2".to_string(), label: "高".to_string() },
        ]).default_value("1"))
        .submit_label("创建任务")
}

/// 创建记录的表单
pub fn create_entry_form() -> FormSchema {
    FormSchema::new("创建新记录", "builtin.create_entry")
        .description("记录你的想法")
        .field(FormField::textarea("content", "内容").required().placeholder("写下你的想法..."))
        .field(FormField::select("entry_type", "类型", vec![
            SelectOption { value: "note".to_string(), label: "笔记".to_string() },
            SelectOption { value: "idea".to_string(), label: "想法".to_string() },
            SelectOption { value: "diary".to_string(), label: "日记".to_string() },
        ]).default_value("note"))
        .submit_label("保存")
}

/// 搜索的表单
pub fn search_form() -> FormSchema {
    FormSchema::new("搜索", "builtin.search")
        .description("搜索你的记录")
        .field(FormField::text("query", "关键词").required().placeholder("输入搜索关键词..."))
        .field(FormField::select("entry_type", "类型筛选", vec![
            SelectOption { value: "".to_string(), label: "全部".to_string() },
            SelectOption { value: "note".to_string(), label: "笔记".to_string() },
            SelectOption { value: "task".to_string(), label: "任务".to_string() },
            SelectOption { value: "idea".to_string(), label: "想法".to_string() },
        ]))
        .submit_label("搜索")
}

// ============================================================================
// 测试
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_skill_builder() {
        let skill = Skill::builder("builtin.test", "测试技能")
            .version("1.0.0")
            .description_short("一个测试技能")
            .description_long("这是一个用于测试的技能")
            .risk_level(RiskLevel::R1)
            .tags(vec!["test".to_string(), "demo".to_string()])
            .build();

        assert_eq!(skill.id, "builtin.test");
        assert_eq!(skill.name, "测试技能");
        assert_eq!(skill.risk_level, RiskLevel::R1);
        assert!(!skill.schema_hash.is_empty());
    }

    #[test]
    fn test_skill_serialization() {
        let skill = Skill::builder("builtin.list_tasks", "查看任务")
            .description_short("列出用户的任务列表")
            .risk_level(RiskLevel::R0)
            .build();

        let json = serde_json::to_string(&skill).unwrap();
        let deserialized: Skill = serde_json::from_str(&json).unwrap();

        assert_eq!(skill.id, deserialized.id);
        assert_eq!(skill.name, deserialized.name);
    }

    #[test]
    fn test_risk_level_ordering() {
        assert!(RiskLevel::R0 < RiskLevel::R1);
        assert!(RiskLevel::R1 < RiskLevel::R2);
        assert!(RiskLevel::R2 < RiskLevel::R3);
    }

    #[test]
    fn test_skill_call() {
        let call = SkillCall::new("builtin.search", serde_json::json!({"query": "test"}))
            .with_dry_run(true)
            .with_idempotency_key("key-123");

        assert_eq!(call.skill_id, "builtin.search");
        assert!(call.dry_run);
        assert_eq!(call.idempotency_key, Some("key-123".to_string()));
    }

    #[test]
    fn test_skill_result() {
        let result = SkillResult::success(
            "call-1".to_string(),
            "trace-1".to_string(),
            serde_json::json!({"tasks": []}),
        )
        .with_duration(100)
        .with_side_effect(SideEffect::created("task", "task-1"));

        assert!(result.status.is_success());
        assert_eq!(result.duration_ms, 100);
        assert_eq!(result.side_effects.len(), 1);
    }

    #[test]
    fn test_execution_status() {
        assert!(ExecutionStatus::Success.is_success());
        assert!(ExecutionStatus::PartialSuccess.is_success());
        assert!(!ExecutionStatus::Failed.is_success());

        assert!(ExecutionStatus::Success.is_terminal());
        assert!(!ExecutionStatus::RequiresConfirmation {
            prompt: "确认?".to_string()
        }
        .is_terminal());
    }

    #[test]
    fn test_skill_match() {
        let match_result = SkillMatch::new(
            "trace-1".to_string(),
            "builtin.search".to_string(),
            serde_json::json!({"query": "test"}),
        )
        .with_confidence(0.95)
        .with_reasoning("用户明确表示要搜索")
        .validated();

        assert_eq!(match_result.confidence, 0.95);
        assert!(match_result.validation_passed);
    }
}


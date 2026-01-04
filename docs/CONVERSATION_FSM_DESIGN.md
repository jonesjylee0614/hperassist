# HyperAssist 对话状态机架构设计

> 版本: 1.0  
> 更新: 2026-01-04  
> 状态: 设计中

## 1. 问题诊断

### 1.1 核心问题

当前 HyperAssist 的对话系统存在 **"不连贯性"** 问题：

1. **对话状态与任务状态脱节** — 用户输入与系统行为之间缺少明确映射
2. **AI 角色混用** — 任务管理器/生活助理/记录工具/闲聊助手频繁切换
3. **系统行为不可预测** — 用户无法建立稳定的心理模型

### 1.2 可复现证据（缺陷脚本）

| # | 输入 | 期望行为 | 实际行为 | 问题分类 |
|---|------|---------|---------|---------|
| 1 | "一会跑步" | 询问："要创建任务吗？仅记录？还是只是聊聊？" | 直接进入"跑步关怀"流程或随机创建任务 | 缺少澄清 |
| 2 | "帮我记一下明天开会" | 确认：创建任务？创建日程？时间是几点？ | 随机选择 Entry 类型，时间解析不确定 | 槽位缺失 |
| 3 | "今天有点累" | 识别为闲聊/情绪记录，不执行写操作 | 可能被当作状态记录并写入 DB | 写入无确认 |
| 4 | "删除第一条" | 确认：删除哪个列表的第一条？任务还是记录？ | 依赖隐式 list_context，可能误删 | 上下文粘连 |
| 5 | "算了，不要了" | 取消当前流程，回到 IDLE | 可能被当作新意图处理 | 缺少取消机制 |

### 1.3 技术问题定位

```
现有代码链路：
UserInput → IntentParser (硬枚举) → Planner (直接生成) → Executor (直接写DB)
           ↓
           无 confidence
           无 DISAMBIGUATE
           无 Effects 层
           无 user_confirmed
```

**关键缺陷**：

1. `Intent` 是硬编码枚举，缺少 `confidence`、`ambiguity`、`missing_slots`
2. `Session` 只存 `messages` 和 `list_context`，不是状态机
3. `Planner` 直接生成计划，跳过澄清环节
4. 写入操作没有经过 `Effects` 层，无法审计/回滚

---

## 2. 架构总览

### 2.1 目标架构

```
┌──────────────────────────────────────────────────────────────────────────┐
│                        Conversation FSM Layer                            │
├──────────────────────────────────────────────────────────────────────────┤
│                                                                          │
│   ┌─────────────────────────────────────────────────────────────────┐   │
│   │                    Orchestrator (中控编排器)                      │   │
│   │                                                                   │   │
│   │   classify() → decide() → disambiguate() → plan() → execute()    │   │
│   └───────────────────────────────┬───────────────────────────────────┘   │
│                                   │                                      │
│   ┌───────────────────┬───────────┴───────────┬───────────────────┐    │
│   │                   │                       │                   │    │
│   │   SessionState    │     FlowState         │   WorkspaceState  │    │
│   │   (会话域)        │     (事务域)          │   (真相源)         │    │
│   │                   │                       │                   │    │
│   │   • mode          │   • active_flow       │   • tasks         │    │
│   │   • confidence    │   • step              │   • entries       │    │
│   │   • last_intent   │   • slots             │   • calendar      │    │
│   │                   │   • expires_at        │                   │    │
│   └───────────────────┴───────────────────────┴───────────────────┘    │
│                                   │                                      │
│                                   ▼                                      │
│   ┌─────────────────────────────────────────────────────────────────┐   │
│   │                      Effects Layer (副作用层)                     │   │
│   │                                                                   │   │
│   │   • 所有写入必须经过 Effects                                      │   │
│   │   • 每个 Effect 带 source, plan_id, trace_id, user_confirmed     │   │
│   │   • 支持 rollback                                                │   │
│   └─────────────────────────────────────────────────────────────────┘   │
│                                                                          │
└──────────────────────────────────────────────────────────────────────────┘
```

### 2.2 核心原则

1. **状态独立于历史** — Session 状态通过状态机推进，不从历史消息推断
2. **写入必须确认** — 所有 Workspace 写入经过 Effects 层，可审计可回滚
3. **LLM 只产方案** — LLM 只能输出 intent/plan/message，不能直写 DB
4. **澄清优先执行** — 不确定时先澄清，不硬选

---

## 3. 状态机设计

### 3.1 顶层状态机 (Macro FSM)

```
                          ┌─────────────────────────────────────┐
                          │                                     │
                          │              ┌──────────┐           │
                          │     ┌────────│  IDLE    │◀────┐     │
                          │     │        └────┬─────┘     │     │
                          │     │             │           │     │
                          │     │        user_input       │     │
                          │     │             │           │     │
                          │     │             ▼           │     │
                          │     │   ┌─────────────────┐   │     │
                          │     │   │ INTENT_CLASSIFY │   │     │
                          │     │   └────────┬────────┘   │     │
                          │     │            │            │     │
                          │     │      ┌─────┴─────┐      │     │
                          │     │      │           │      │     │
                          │     │ need_clarify  confident │     │
                          │     │      │           │      │     │
                          │     │      ▼           ▼      │     │
                          │     │ ┌──────────┐  ┌──────┐  │     │
                          │     │ │DISAMBIG- │  │ PLAN │  │     │
                          │     │ │  UATE    │  └──┬───┘  │     │
                          │     │ └────┬─────┘    │       │     │
                          │     │      │          │       │     │
                          │     │ clarified      │       │     │
                          │     │      │          │       │     │
                          │     │      └────┬─────┘       │     │
                          │     │           │             │     │
                          │     │           ▼             │     │
                          │     │      ┌─────────┐        │     │
                          │     │      │ EXECUTE │        │     │
                          │     │      └────┬────┘        │     │
                          │     │           │             │     │
                          │     │           ▼             │     │
                          │     │      ┌─────────┐        │     │
                          │     └──────│ CONFIRM │────────┘     │
                          │            └─────────┘              │
                          │                                     │
                          │        cancel/timeout/back          │
                          │     ─────────────────────────►      │
                          │                                     │
                          └─────────────────────────────────────┘
```

### 3.2 状态定义

```rust
/// 对话状态机状态
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConversationState {
    /// 等待输入（无活动流程）
    Idle,
    /// 解析意图 + 提取实体（不执行）
    IntentClassify,
    /// 意图/槽位不确定 → 澄清
    Disambiguate,
    /// 生成可执行计划
    Plan,
    /// 执行工具/写入 Workspace
    Execute,
    /// 明确反馈 + 下一步建议
    Confirm,
}
```

### 3.3 状态转换 Guard 条件（核心护栏）

#### 3.3.1 触发澄清的条件（任一满足）

```rust
/// 澄清 Guard 条件
pub struct DisambiguateGuard;

impl DisambiguateGuard {
    /// 判断是否需要澄清
    pub fn needs_clarification(intent: &IntentV2, context: &SessionContext) -> bool {
        // 规则 1: 置信度低于阈值
        if intent.confidence < Self::confidence_threshold(intent.domain) {
            return true;
        }
        
        // 规则 2: 多意图冲突（Top-2 置信度接近）
        if let Some(candidates) = &intent.candidates {
            if candidates.len() >= 2 {
                let diff = candidates[0].confidence - candidates[1].confidence;
                if diff < 0.15 {
                    return true;
                }
            }
        }
        
        // 规则 3: 会写入 Workspace 但关键槽缺失
        if intent.action.is_write_operation() {
            if intent.missing_slots.iter().any(|s| s.is_required) {
                return true;
            }
        }
        
        // 规则 4: 输入是陈述句且可能被误当指令
        if Self::is_statement_ambiguous(&intent.original_input, &intent.domain) {
            return true;
        }
        
        false
    }
    
    /// 按域调整置信度阈值
    fn confidence_threshold(domain: &IntentDomain) -> f32 {
        match domain {
            IntentDomain::Task => 0.80,    // 任务操作要求更高
            IntentDomain::Calendar => 0.80,
            IntentDomain::Note => 0.70,
            IntentDomain::Search => 0.65,  // 只读操作可以宽松
            IntentDomain::Chat => 0.50,
            _ => 0.75,
        }
    }
    
    /// 检测陈述句歧义（如"一会跑步"、"今天有点累"）
    fn is_statement_ambiguous(input: &str, domain: &IntentDomain) -> bool {
        // 陈述句模式
        let statement_patterns = [
            "一会", "等会", "待会", "马上",  // 时间模糊
            "有点", "感觉", "好像", "可能",  // 情绪/不确定
            "想", "要",                      // 意愿但非命令
        ];
        
        let is_statement = statement_patterns.iter().any(|p| input.contains(p));
        
        // 陈述句 + 非明确 Chat 域 = 需要澄清
        is_statement && !matches!(domain, IntentDomain::Chat)
    }
}
```

#### 3.3.2 允许直接执行的条件

```rust
impl DisambiguateGuard {
    /// 判断是否可以直接执行（跳过澄清）
    pub fn can_execute_directly(intent: &IntentV2) -> bool {
        // 条件 1: 高置信度 + 只读操作
        if intent.confidence >= 0.85 && intent.action.is_read_only() {
            return true;
        }
        
        // 条件 2: 写操作但槽齐全 + 用户显式命令格式
        if intent.action.is_write_operation() {
            let all_slots_filled = intent.missing_slots.is_empty();
            let is_explicit_command = Self::is_explicit_command(&intent.original_input);
            
            if all_slots_filled && is_explicit_command && intent.confidence >= 0.80 {
                return true;
            }
        }
        
        false
    }
    
    /// 检测显式命令格式（如"创建任务：跑步 21:30 提醒 10 分钟"）
    fn is_explicit_command(input: &str) -> bool {
        let command_patterns = [
            r"^创建(任务|记录|日程)",
            r"^添加(任务|记录|日程)",
            r"^新建(任务|记录|日程)",
            r"^删除(任务|记录)",
            r"^完成(任务)",
            r"^搜索",
            r"^查找",
            r"^列出",
        ];
        
        command_patterns.iter().any(|p| {
            regex::Regex::new(p).map(|r| r.is_match(input)).unwrap_or(false)
        })
    }
}
```

### 3.4 状态转换表

| 当前状态 | 事件/条件 | 下一状态 | Guard |
|---------|----------|---------|-------|
| Idle | user_input | IntentClassify | - |
| IntentClassify | confidence >= T && read_only | Plan | `can_execute_directly` |
| IntentClassify | confidence >= T && write && slots_full && explicit | Plan | `can_execute_directly` |
| IntentClassify | confidence < T \|\| multi_intent \|\| missing_slots | Disambiguate | `needs_clarification` |
| Disambiguate | user_clarified | IntentClassify | 重新分类 |
| Disambiguate | cancel \|\| timeout | Idle | 清除 FlowState |
| Plan | plan_ready | Execute | 计划验证通过 |
| Plan | plan_failed | Confirm | 返回错误消息 |
| Execute | effects_applied | Confirm | - |
| Execute | effects_failed | Confirm | 返回错误 + rollback |
| Confirm | user_ack \|\| auto_close | Idle | - |
| Any | "算了"/"取消"/"不要了" | Idle | 强制取消 |
| Any | timeout(FlowState.expires_at) | Idle | 自动过期 |

---

## 4. 核心数据结构

### 4.1 意图 V2（带不确定性表达）

```rust
/// 意图定义 V2（带置信度和不确定性）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntentV2 {
    /// 唯一 ID
    pub id: String,
    /// 关联的 Trace ID
    pub trace_id: String,
    
    // === 意图分类 ===
    /// 领域（Task/Calendar/Note/Search/Chat/Device）
    pub domain: IntentDomain,
    /// 动作（Create/Update/Delete/List/Query/Complete）
    pub action: IntentAction,
    /// 对象类型
    pub object: Option<String>,
    
    // === 槽位 ===
    /// 提取的槽位
    pub slots: HashMap<String, SlotValue>,
    /// 缺失的槽位（含必填/可选标记）
    pub missing_slots: Vec<MissingSlot>,
    
    // === 不确定性 ===
    /// 置信度 (0.0 - 1.0)
    pub confidence: f32,
    /// 是否需要澄清
    pub needs_disambiguation: bool,
    /// 澄清原因（可能多个）
    pub disambiguation_reasons: Vec<String>,
    /// 候选意图（Top-K）
    pub candidates: Option<Vec<IntentCandidate>>,
    
    // === 元数据 ===
    /// 原始输入
    pub original_input: String,
    /// LLM 推理过程
    pub reasoning: Option<String>,
    /// 分类耗时（ms）
    pub classify_duration_ms: u64,
}

/// 意图领域
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum IntentDomain {
    Task,      // 任务
    Calendar,  // 日历
    Note,      // 记录
    Search,    // 检索
    Device,    // 设备/设置
    Chat,      // 闲聊/问答
    Unknown,   // 未知
}

/// 意图动作
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum IntentAction {
    Create,
    Update,
    Delete,
    Complete,
    List,
    Query,
    Snooze,
    None,  // 纯对话
}

impl IntentAction {
    /// 是否是写操作
    pub fn is_write_operation(&self) -> bool {
        matches!(self, Self::Create | Self::Update | Self::Delete | Self::Complete)
    }
    
    /// 是否是只读操作
    pub fn is_read_only(&self) -> bool {
        matches!(self, Self::List | Self::Query | Self::None)
    }
}

/// 槽位值
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlotValue {
    pub value: serde_json::Value,
    pub confidence: f32,
    pub source: SlotSource,
}

/// 槽位来源
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum SlotSource {
    Extracted,  // 从输入提取
    Default,    // 使用默认值
    Inferred,   // 从上下文推断
    UserConfirmed, // 用户确认
}

/// 缺失槽位
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MissingSlot {
    pub name: String,
    pub is_required: bool,
    pub description: String,
    pub default_value: Option<serde_json::Value>,
}
```

### 4.2 会话状态（SessionState）

```rust
/// 会话状态（不仅仅是历史）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionState {
    /// 会话 ID
    pub id: String,
    
    // === 状态机状态 ===
    /// 当前 FSM 状态
    pub fsm_state: ConversationState,
    /// 上一个 FSM 状态（用于 back）
    pub prev_fsm_state: Option<ConversationState>,
    
    // === 交互模式 ===
    /// 当前模式
    pub mode: SessionMode,
    
    // === 意图上下文 ===
    /// 最近一次意图
    pub last_intent: Option<IntentV2>,
    /// 意图历史（最近 5 条，用于模式识别）
    pub intent_history: Vec<IntentSummary>,
    
    // === 对话历史 ===
    /// 消息历史（最近 N 条）
    pub messages: Vec<SessionMessage>,
    
    // === 列表上下文 ===
    /// 当前活动的列表上下文
    pub list_context: Option<ListContext>,
    
    // === 时间戳 ===
    pub created_at: i64,
    pub updated_at: i64,
    pub expires_at: i64,
}

/// 会话模式
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SessionMode {
    /// 普通对话
    Chat,
    /// OS 控制模式（执行命令）
    OsControl,
    /// 流程中（多步骤任务）
    InFlow,
}
```

### 4.3 事务状态（FlowState）

```rust
/// 短期事务状态（防止跨轮粘连）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FlowState {
    /// 流程 ID
    pub flow_id: String,
    /// 关联的 Session ID
    pub session_id: String,
    
    // === 流程定义 ===
    /// 流程类型
    pub flow_type: FlowType,
    /// 当前步骤
    pub current_step: u32,
    /// 总步骤数
    pub total_steps: u32,
    
    // === 槽位收集 ===
    /// 已收集的槽位
    pub collected_slots: HashMap<String, SlotValue>,
    /// 待收集的槽位
    pub pending_slots: Vec<String>,
    
    // === 生成的计划 ===
    /// 执行计划（如果已生成）
    pub plan: Option<AgentPlan>,
    /// 计划执行进度
    pub plan_progress: Option<PlanProgress>,
    
    // === 生命周期 ===
    /// 创建时间
    pub created_at: i64,
    /// 过期时间（TTL，默认 10 分钟）
    pub expires_at: i64,
    /// 流程状态
    pub status: FlowStatus,
    
    // === 回退支持 ===
    /// 历史槽位快照（用于 step_back）
    pub slot_history: Vec<SlotSnapshot>,
}

/// 流程类型
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FlowType {
    /// 创建任务
    CreateTask,
    /// 创建日程
    CreateCalendarEvent,
    /// 创建记录
    CreateNote,
    /// 搜索
    Search,
    /// 多步骤 Agent 任务
    AgentTask,
}

/// 流程状态
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FlowStatus {
    /// 收集槽位中
    CollectingSlots,
    /// 等待确认
    AwaitingConfirmation,
    /// 执行中
    Executing,
    /// 已完成
    Completed,
    /// 已取消
    Cancelled,
    /// 已过期
    Expired,
}

/// 槽位快照（用于回退）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlotSnapshot {
    pub step: u32,
    pub slots: HashMap<String, SlotValue>,
    pub timestamp: i64,
}

impl FlowState {
    /// 检查是否过期
    pub fn is_expired(&self) -> bool {
        chrono::Utc::now().timestamp_millis() > self.expires_at
    }
    
    /// 取消流程
    pub fn cancel(&mut self) {
        self.status = FlowStatus::Cancelled;
    }
    
    /// 回退到上一步
    pub fn step_back(&mut self) -> bool {
        if let Some(snapshot) = self.slot_history.pop() {
            self.current_step = snapshot.step;
            self.collected_slots = snapshot.slots;
            true
        } else {
            false
        }
    }
    
    /// 保存当前槽位快照
    pub fn save_snapshot(&mut self) {
        self.slot_history.push(SlotSnapshot {
            step: self.current_step,
            slots: self.collected_slots.clone(),
            timestamp: chrono::Utc::now().timestamp_millis(),
        });
        
        // 最多保留 10 个快照
        if self.slot_history.len() > 10 {
            self.slot_history.remove(0);
        }
    }
}
```

### 4.4 Effects 层（副作用管理）

```rust
/// 副作用定义
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Effect {
    /// Effect ID
    pub id: String,
    /// 关联的 Plan ID
    pub plan_id: String,
    /// 关联的 Trace ID
    pub trace_id: String,
    /// 关联的 Session ID
    pub session_id: String,
    
    // === 操作定义 ===
    /// 操作类型
    pub operation: EffectOperation,
    /// 目标资源类型
    pub resource_type: String,
    /// 目标资源 ID（更新/删除时）
    pub resource_id: Option<String>,
    /// 操作数据
    pub data: serde_json::Value,
    
    // === 确认状态 ===
    /// 是否需要用户确认
    pub requires_confirmation: bool,
    /// 用户是否已确认
    pub user_confirmed: bool,
    /// 确认时间
    pub confirmed_at: Option<i64>,
    
    // === 执行状态 ===
    /// 执行状态
    pub status: EffectStatus,
    /// 执行时间
    pub executed_at: Option<i64>,
    /// 错误信息
    pub error: Option<String>,
    
    // === 回滚支持 ===
    /// 回滚数据（执行前的快照）
    pub rollback_data: Option<serde_json::Value>,
    /// 是否已回滚
    pub rolled_back: bool,
    
    // === 审计 ===
    /// 来源（assistant/user/system）
    pub source: String,
    /// 创建时间
    pub created_at: i64,
}

/// Effect 操作类型
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EffectOperation {
    Create,
    Update,
    Delete,
    Complete,
}

/// Effect 执行状态
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EffectStatus {
    Pending,          // 待执行
    AwaitingConfirm,  // 等待确认
    Executing,        // 执行中
    Completed,        // 已完成
    Failed,           // 失败
    RolledBack,       // 已回滚
}

/// Effects 管理器
pub struct EffectsManager {
    db: Arc<Database>,
}

impl EffectsManager {
    /// 应用 Effect（必须经过此方法写入 Workspace）
    pub async fn apply(&self, effect: &mut Effect) -> AppResult<()> {
        // 1. 检查是否需要确认
        if effect.requires_confirmation && !effect.user_confirmed {
            effect.status = EffectStatus::AwaitingConfirm;
            return Err(AppError::ConfirmationRequired(
                self.generate_confirmation_prompt(effect)
            ));
        }
        
        // 2. 保存回滚数据（如果是更新/删除）
        if matches!(effect.operation, EffectOperation::Update | EffectOperation::Delete) {
            effect.rollback_data = self.snapshot_resource(
                &effect.resource_type,
                effect.resource_id.as_deref(),
            ).await.ok();
        }
        
        // 3. 执行操作
        effect.status = EffectStatus::Executing;
        let result = self.execute_operation(effect).await;
        
        // 4. 更新状态
        match result {
            Ok(_) => {
                effect.status = EffectStatus::Completed;
                effect.executed_at = Some(chrono::Utc::now().timestamp_millis());
            }
            Err(e) => {
                effect.status = EffectStatus::Failed;
                effect.error = Some(e.to_string());
            }
        }
        
        // 5. 写入审计日志
        self.write_audit_log(effect).await?;
        
        result
    }
    
    /// 回滚 Effect
    pub async fn rollback(&self, effect: &mut Effect) -> AppResult<()> {
        if effect.rolled_back {
            return Err(AppError::AlreadyRolledBack);
        }
        
        if let Some(rollback_data) = &effect.rollback_data {
            // 执行回滚
            self.restore_resource(
                &effect.resource_type,
                effect.resource_id.as_deref(),
                rollback_data,
            ).await?;
            
            effect.rolled_back = true;
            effect.status = EffectStatus::RolledBack;
            
            // 写入审计日志
            self.write_audit_log(effect).await?;
        }
        
        Ok(())
    }
    
    /// 生成确认提示
    fn generate_confirmation_prompt(&self, effect: &Effect) -> String {
        match effect.operation {
            EffectOperation::Create => {
                format!("即将创建 {}，确认吗？", effect.resource_type)
            }
            EffectOperation::Update => {
                format!("即将更新 {} ({})，确认吗？", 
                    effect.resource_type,
                    effect.resource_id.as_deref().unwrap_or("unknown")
                )
            }
            EffectOperation::Delete => {
                format!("⚠️ 即将删除 {} ({})，此操作不可逆，确认吗？",
                    effect.resource_type,
                    effect.resource_id.as_deref().unwrap_or("unknown")
                )
            }
            EffectOperation::Complete => {
                format!("即将完成 {} ({})，确认吗？",
                    effect.resource_type,
                    effect.resource_id.as_deref().unwrap_or("unknown")
                )
            }
        }
    }
}
```

---

## 5. 风险分级确认策略

### 5.1 Risk-based Confirmation

| 风险等级 | 操作类型 | 确认策略 | 示例 |
|---------|---------|---------|------|
| R0 (无风险) | 只读查询、闲聊 | 不确认 | 搜索、列表、问答 |
| R1 (低风险) | 创建 Note、无提醒任务 | 单句确认 + 带默认 | "记录一下：xxx，要保存吗？" |
| R2 (中风险) | 创建带提醒任务、修改任务 | 必须确认 + 显示变更 | "创建任务：跑步 21:30，提前10分钟提醒。确认？" |
| R3 (高风险) | 删除、完成、发送消息、日程冲突 | 强制确认 + 变更摘要 + 冷却期 | "⚠️ 删除任务「xxx」？此操作不可逆。" |

### 5.2 确认策略实现

```rust
/// 风险等级
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum RiskLevel {
    R0 = 0,  // 只读
    R1 = 1,  // 低风险写入
    R2 = 2,  // 中风险
    R3 = 3,  // 高风险
}

/// 确认策略
pub struct ConfirmationPolicy;

impl ConfirmationPolicy {
    /// 评估操作风险等级
    pub fn assess_risk(intent: &IntentV2, context: &SessionContext) -> RiskLevel {
        match intent.action {
            // 只读操作
            IntentAction::List | IntentAction::Query | IntentAction::None => RiskLevel::R0,
            
            // 创建操作
            IntentAction::Create => {
                match intent.domain {
                    IntentDomain::Note => RiskLevel::R1,
                    IntentDomain::Task => {
                        // 有提醒 = R2，无提醒 = R1
                        if intent.slots.contains_key("reminder") {
                            RiskLevel::R2
                        } else {
                            RiskLevel::R1
                        }
                    }
                    IntentDomain::Calendar => {
                        // 检查日程冲突
                        if Self::has_calendar_conflict(intent, context) {
                            RiskLevel::R3
                        } else {
                            RiskLevel::R2
                        }
                    }
                    _ => RiskLevel::R1,
                }
            }
            
            // 更新操作
            IntentAction::Update | IntentAction::Complete | IntentAction::Snooze => RiskLevel::R2,
            
            // 删除操作
            IntentAction::Delete => RiskLevel::R3,
        }
    }
    
    /// 是否需要确认
    pub fn requires_confirmation(risk: RiskLevel) -> bool {
        risk >= RiskLevel::R1
    }
    
    /// 生成确认消息
    pub fn generate_confirmation_message(
        intent: &IntentV2,
        risk: RiskLevel,
        preview: &EffectPreview,
    ) -> ConfirmationMessage {
        match risk {
            RiskLevel::R0 => ConfirmationMessage::none(),
            
            RiskLevel::R1 => ConfirmationMessage::simple(
                format!("要{}吗？", preview.summary),
                vec!["是".to_string(), "否".to_string()],
            ),
            
            RiskLevel::R2 => ConfirmationMessage::detailed(
                format!("即将{}：", preview.action_desc),
                preview.changes.clone(),
                vec!["确认".to_string(), "修改".to_string(), "取消".to_string()],
            ),
            
            RiskLevel::R3 => ConfirmationMessage::critical(
                format!("⚠️ 高风险操作：{}", preview.action_desc),
                preview.changes.clone(),
                preview.warnings.clone(),
                vec!["确认执行".to_string(), "取消".to_string()],
            ),
        }
    }
}
```

---

## 6. 澄清策略引擎

### 6.1 Disambiguator 设计

```rust
/// 澄清器
pub struct Disambiguator {
    llm_client: Arc<dyn LLMClient>,
}

impl Disambiguator {
    /// 生成澄清问题
    pub async fn generate_clarification(
        &self,
        intent: &IntentV2,
        context: &SessionContext,
    ) -> AppResult<ClarificationRequest> {
        // 分析需要澄清的原因
        let reasons = &intent.disambiguation_reasons;
        
        // 优先级排序
        let priority_questions = self.prioritize_questions(intent, reasons);
        
        // 生成单一澄清问题（避免多问）
        let question = self.generate_single_question(&priority_questions[0], intent).await?;
        
        Ok(ClarificationRequest {
            question,
            options: self.generate_options(&priority_questions[0], intent),
            default_option: self.get_default_option(&priority_questions[0], intent),
            timeout_action: ClarificationTimeout::UseDefault,
        })
    }
    
    /// 问题优先级排序
    fn prioritize_questions(
        &self,
        intent: &IntentV2,
        reasons: &[String],
    ) -> Vec<ClarificationPriority> {
        // 优先级：
        // 1. 是否写入系统（任务/记录/仅聊天）
        // 2. 关键槽位（时间、对象、范围）
        // 3. 次要槽位（提醒、优先级、标签）
        
        let mut priorities = Vec::new();
        
        // 检查是否需要确认写入意图
        if reasons.contains(&"domain_ambiguous".to_string()) {
            priorities.push(ClarificationPriority {
                priority: 1,
                question_type: QuestionType::ConfirmWriteIntent,
                slot: None,
            });
        }
        
        // 检查关键槽位缺失
        for slot in &intent.missing_slots {
            if slot.is_required {
                priorities.push(ClarificationPriority {
                    priority: 2,
                    question_type: QuestionType::FillSlot,
                    slot: Some(slot.name.clone()),
                });
            }
        }
        
        // 次要槽位
        for slot in &intent.missing_slots {
            if !slot.is_required {
                priorities.push(ClarificationPriority {
                    priority: 3,
                    question_type: QuestionType::FillSlot,
                    slot: Some(slot.name.clone()),
                });
            }
        }
        
        priorities.sort_by_key(|p| p.priority);
        priorities
    }
    
    /// 生成单一问题（不要多问）
    async fn generate_single_question(
        &self,
        priority: &ClarificationPriority,
        intent: &IntentV2,
    ) -> AppResult<String> {
        match priority.question_type {
            QuestionType::ConfirmWriteIntent => {
                // 示例："一会跑步" → "要把'跑步'创建成任务吗？默认设为今天 21:00。"
                Ok(format!(
                    "要把「{}」创建成任务吗？还是只想聊聊？",
                    self.extract_key_content(&intent.original_input)
                ))
            }
            QuestionType::FillSlot => {
                let slot_name = priority.slot.as_ref().unwrap();
                self.generate_slot_question(slot_name, intent).await
            }
        }
    }
    
    /// 生成选项
    fn generate_options(
        &self,
        priority: &ClarificationPriority,
        intent: &IntentV2,
    ) -> Vec<ClarificationOption> {
        match priority.question_type {
            QuestionType::ConfirmWriteIntent => {
                vec![
                    ClarificationOption {
                        label: "创建任务".to_string(),
                        value: "create_task".to_string(),
                        is_default: true,
                    },
                    ClarificationOption {
                        label: "仅记录".to_string(),
                        value: "create_note".to_string(),
                        is_default: false,
                    },
                    ClarificationOption {
                        label: "不用".to_string(),
                        value: "cancel".to_string(),
                        is_default: false,
                    },
                ]
            }
            QuestionType::FillSlot => {
                // 根据槽位类型生成选项
                self.generate_slot_options(priority.slot.as_ref().unwrap(), intent)
            }
        }
    }
}

/// 澄清请求
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClarificationRequest {
    /// 问题文本
    pub question: String,
    /// 可选选项
    pub options: Vec<ClarificationOption>,
    /// 默认选项
    pub default_option: Option<String>,
    /// 超时处理策略
    pub timeout_action: ClarificationTimeout,
}

/// 澄清选项
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClarificationOption {
    pub label: String,
    pub value: String,
    pub is_default: bool,
}

/// 超时处理策略
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum ClarificationTimeout {
    UseDefault,  // 使用默认值
    Cancel,      // 取消操作
    AskAgain,    // 再问一次
}
```

---

## 7. 中控编排器（Orchestrator）

```rust
/// 中控编排器 - 状态机驱动器
pub struct Orchestrator {
    /// Session 管理器
    session_manager: Arc<SessionManager>,
    /// Flow 管理器
    flow_manager: Arc<FlowManager>,
    /// 意图分类器
    intent_classifier: Arc<IntentClassifierV2>,
    /// 澄清器
    disambiguator: Arc<Disambiguator>,
    /// 计划生成器
    planner: Arc<Planner>,
    /// Effects 管理器
    effects_manager: Arc<EffectsManager>,
    /// 确认策略
    confirmation_policy: ConfirmationPolicy,
}

impl Orchestrator {
    /// 处理用户输入（主入口）
    pub async fn process(&self, session_id: &str, input: &str) -> AppResult<OrchestratorResponse> {
        // 1. 获取 Session 状态
        let mut session = self.session_manager.get_or_create(Some(session_id)).await?;
        
        // 2. 检查是否有活动 Flow
        let flow = self.flow_manager.get_active_flow(&session.id).await.ok();
        
        // 3. 检查取消/退出命令
        if self.is_cancel_command(input) {
            return self.handle_cancel(&mut session, flow).await;
        }
        
        // 4. 检查 Flow 过期
        if let Some(ref f) = flow {
            if f.is_expired() {
                self.flow_manager.expire_flow(&f.flow_id).await?;
                // 继续处理当前输入
            }
        }
        
        // 5. 根据当前 FSM 状态分发
        match session.fsm_state {
            ConversationState::Idle => {
                self.handle_idle(&mut session, input).await
            }
            ConversationState::IntentClassify => {
                self.handle_intent_classify(&mut session, input).await
            }
            ConversationState::Disambiguate => {
                self.handle_disambiguate(&mut session, input, flow).await
            }
            ConversationState::Plan => {
                self.handle_plan(&mut session, flow).await
            }
            ConversationState::Execute => {
                self.handle_execute(&mut session, flow).await
            }
            ConversationState::Confirm => {
                self.handle_confirm(&mut session, input, flow).await
            }
        }
    }
    
    /// 处理 IDLE 状态
    async fn handle_idle(
        &self,
        session: &mut SessionState,
        input: &str,
    ) -> AppResult<OrchestratorResponse> {
        // 转移到 IntentClassify
        session.fsm_state = ConversationState::IntentClassify;
        self.handle_intent_classify(session, input).await
    }
    
    /// 处理 IntentClassify 状态
    async fn handle_intent_classify(
        &self,
        session: &mut SessionState,
        input: &str,
    ) -> AppResult<OrchestratorResponse> {
        // 1. 意图分类
        let intent = self.intent_classifier.classify(input, &session).await?;
        session.last_intent = Some(intent.clone());
        
        // 2. 应用 Guard 条件
        if DisambiguateGuard::needs_clarification(&intent, &session.into()) {
            // 转移到 Disambiguate
            session.fsm_state = ConversationState::Disambiguate;
            
            // 创建 Flow
            let flow = self.flow_manager.create_flow(&session, &intent).await?;
            
            // 生成澄清问题
            let clarification = self.disambiguator.generate_clarification(&intent, &session.into()).await?;
            
            return Ok(OrchestratorResponse::clarification(clarification));
        }
        
        if DisambiguateGuard::can_execute_directly(&intent) {
            // 转移到 Plan
            session.fsm_state = ConversationState::Plan;
            return self.handle_plan(session, None).await;
        }
        
        // 默认：纯对话
        session.fsm_state = ConversationState::Idle;
        Ok(OrchestratorResponse::chat_response(&intent))
    }
    
    /// 处理 Disambiguate 状态
    async fn handle_disambiguate(
        &self,
        session: &mut SessionState,
        input: &str,
        flow: Option<FlowState>,
    ) -> AppResult<OrchestratorResponse> {
        let mut flow = flow.ok_or(AppError::NoActiveFlow)?;
        
        // 解析用户回复
        let clarification_response = self.parse_clarification_response(input, &flow)?;
        
        // 更新 Flow 槽位
        flow.save_snapshot();  // 保存快照，支持回退
        self.apply_clarification(&mut flow, &clarification_response)?;
        
        // 检查是否还需要澄清
        if flow.pending_slots.is_empty() {
            // 槽位收齐，重新分类
            session.fsm_state = ConversationState::IntentClassify;
            let enriched_input = self.enrich_input_with_slots(&flow);
            return self.handle_intent_classify(session, &enriched_input).await;
        }
        
        // 继续收集槽位
        let next_clarification = self.disambiguator
            .generate_clarification(&session.last_intent.clone().unwrap(), &session.into())
            .await?;
        
        Ok(OrchestratorResponse::clarification(next_clarification))
    }
    
    /// 处理 Plan 状态
    async fn handle_plan(
        &self,
        session: &mut SessionState,
        flow: Option<FlowState>,
    ) -> AppResult<OrchestratorResponse> {
        let intent = session.last_intent.clone().ok_or(AppError::NoIntent)?;
        
        // 生成计划
        let plan = self.planner.generate_from_intent(&intent).await?;
        
        // 验证计划
        let errors = self.planner.validate(&plan);
        if !errors.is_empty() {
            session.fsm_state = ConversationState::Confirm;
            return Ok(OrchestratorResponse::plan_error(errors));
        }
        
        // 更新 Flow
        if let Some(mut flow) = flow {
            flow.plan = Some(plan.clone());
            self.flow_manager.update_flow(&flow).await?;
        }
        
        // 转移到 Execute
        session.fsm_state = ConversationState::Execute;
        self.handle_execute(session, self.flow_manager.get_active_flow(&session.id).await.ok()).await
    }
    
    /// 处理 Execute 状态
    async fn handle_execute(
        &self,
        session: &mut SessionState,
        flow: Option<FlowState>,
    ) -> AppResult<OrchestratorResponse> {
        let flow = flow.ok_or(AppError::NoActiveFlow)?;
        let plan = flow.plan.as_ref().ok_or(AppError::NoPlan)?;
        
        // 生成 Effects
        let effects = self.generate_effects(&plan, session)?;
        
        // 评估风险
        let intent = session.last_intent.as_ref().ok_or(AppError::NoIntent)?;
        let risk = ConfirmationPolicy::assess_risk(intent, &session.into());
        
        // 检查是否需要确认
        if ConfirmationPolicy::requires_confirmation(risk) {
            let preview = self.preview_effects(&effects)?;
            let confirmation = ConfirmationPolicy::generate_confirmation_message(
                intent,
                risk,
                &preview,
            );
            
            session.fsm_state = ConversationState::Confirm;
            return Ok(OrchestratorResponse::confirmation_required(confirmation, effects));
        }
        
        // 直接执行
        let results = self.apply_effects(&effects).await?;
        
        session.fsm_state = ConversationState::Confirm;
        Ok(OrchestratorResponse::execution_result(results))
    }
    
    /// 处理 Confirm 状态
    async fn handle_confirm(
        &self,
        session: &mut SessionState,
        input: &str,
        flow: Option<FlowState>,
    ) -> AppResult<OrchestratorResponse> {
        // 解析确认回复
        if self.is_confirm(input) {
            // 用户确认，执行 Effects
            if let Some(flow) = flow {
                if let Some(effects) = self.get_pending_effects(&flow).await? {
                    let results = self.apply_effects_with_confirmation(&effects).await?;
                    
                    // 完成 Flow
                    self.flow_manager.complete_flow(&flow.flow_id).await?;
                    
                    // 回到 IDLE
                    session.fsm_state = ConversationState::Idle;
                    return Ok(OrchestratorResponse::execution_result(results));
                }
            }
        } else if self.is_modify(input) {
            // 用户要修改，回到 Disambiguate
            if let Some(mut flow) = flow {
                flow.step_back();
                self.flow_manager.update_flow(&flow).await?;
                
                session.fsm_state = ConversationState::Disambiguate;
                return self.handle_disambiguate(session, input, Some(flow)).await;
            }
        }
        
        // 取消或其他
        if let Some(flow) = flow {
            self.flow_manager.cancel_flow(&flow.flow_id).await?;
        }
        
        session.fsm_state = ConversationState::Idle;
        Ok(OrchestratorResponse::cancelled())
    }
    
    /// 检测取消命令
    fn is_cancel_command(&self, input: &str) -> bool {
        let cancel_patterns = ["算了", "取消", "不要了", "不用了", "cancel", "abort"];
        cancel_patterns.iter().any(|p| input.contains(p))
    }
    
    /// 处理取消
    async fn handle_cancel(
        &self,
        session: &mut SessionState,
        flow: Option<FlowState>,
    ) -> AppResult<OrchestratorResponse> {
        if let Some(flow) = flow {
            self.flow_manager.cancel_flow(&flow.flow_id).await?;
        }
        
        session.fsm_state = ConversationState::Idle;
        session.last_intent = None;
        
        Ok(OrchestratorResponse::cancelled())
    }
}
```

---

## 8. 数据一致性与回滚

### 8.1 事务边界

```rust
/// 事务管理器
pub struct TransactionManager {
    db: Arc<Database>,
}

impl TransactionManager {
    /// 在事务中执行 Effects
    pub async fn execute_in_transaction<F, T>(
        &self,
        effects: &[Effect],
        executor: F,
    ) -> AppResult<T>
    where
        F: FnOnce(&Transaction) -> AppResult<T>,
    {
        let conn = self.db.get_conn()?;
        let tx = conn.transaction()?;
        
        // 记录事务开始
        let tx_id = uuid::Uuid::new_v4().to_string();
        self.log_transaction_start(&tx_id, effects)?;
        
        match executor(&tx) {
            Ok(result) => {
                tx.commit()?;
                self.log_transaction_commit(&tx_id)?;
                Ok(result)
            }
            Err(e) => {
                tx.rollback()?;
                self.log_transaction_rollback(&tx_id, &e)?;
                Err(e)
            }
        }
    }
}
```

### 8.2 回滚策略

```rust
impl EffectsManager {
    /// 批量回滚（按时间倒序）
    pub async fn batch_rollback(&self, effects: &[Effect]) -> AppResult<RollbackResult> {
        let mut results = Vec::new();
        
        // 按执行时间倒序回滚
        let mut sorted_effects = effects.to_vec();
        sorted_effects.sort_by_key(|e| std::cmp::Reverse(e.executed_at));
        
        for mut effect in sorted_effects {
            match self.rollback(&mut effect).await {
                Ok(_) => {
                    results.push(RollbackItemResult::success(&effect));
                }
                Err(e) => {
                    results.push(RollbackItemResult::failed(&effect, e));
                    // 记录失败但继续尝试回滚其他
                }
            }
        }
        
        Ok(RollbackResult { items: results })
    }
}
```

---

## 9. 渐进式迁移路径

### Phase 1: Intent V2 + 澄清策略（2 周）

**目标**：解决"不连贯性"的核心问题 — 不确定意图直接执行

**改动范围**：
- 新增 `intent_v2` 模块（保留旧 `intent` 兼容）
- 新增 `disambiguator` 模块
- 修改 `IntentParser` 返回 `IntentV2`
- 新增 `DisambiguateGuard` 拦截规则

**验收标准**：
- [ ] "一会跑步" 触发澄清："要创建任务吗？"
- [ ] "帮我记一下明天开会" 询问时间
- [ ] "今天有点累" 识别为闲聊，不写入

### Phase 2: FlowState + 取消/回退（1 周）

**目标**：解决"流程粘连"和"无法取消"问题

**改动范围**：
- 新增 `flow_state` 模块
- 新增 `FlowManager`
- 修改 `SessionManager` 关联 FlowState
- 实现 cancel/step_back/expires_at

**验收标准**：
- [ ] "算了" 能取消当前流程
- [ ] "改成 21:30" 能回退修改槽位
- [ ] 流程超时（10分钟）自动结束

### Phase 3: Effects 层 + Workspace 真相源（2 周）

**目标**：实现可审计、可回滚的写入

**改动范围**：
- 新增 `effects` 模块
- 重构所有写入操作经过 `EffectsManager`
- 实现 rollback_data 快照
- 实现审计日志

**验收标准**：
- [ ] 所有写入带 trace_id, source, user_confirmed
- [ ] 支持单个 Effect 回滚
- [ ] 审计日志可查询

### Phase 4: Orchestrator + FSM 完整实现（2 周）

**目标**：完整的状态机驱动架构

**改动范围**：
- 新增 `orchestrator` 模块
- 迁移现有 `commands/llm.rs` 到 Orchestrator
- 实现 6 状态完整转换
- 前端适配新 API

**验收标准**：
- [ ] 完整 trace 可追踪：input → intent → plan → effects → result
- [ ] 所有状态转换有 guard 条件
- [ ] 前端显示当前 FSM 状态

---

## 10. 文件结构

```
src-tauri/src/
├── conversation/              # 新增：对话状态机模块
│   ├── mod.rs
│   ├── fsm.rs                 # 状态机定义
│   ├── orchestrator.rs        # 中控编排器
│   ├── guard.rs               # Guard 条件
│   └── types.rs               # 类型定义
│
├── intent_v2/                 # 新增：意图 V2 模块
│   ├── mod.rs
│   ├── classifier.rs          # 意图分类器
│   ├── types.rs               # IntentV2 定义
│   └── slot_extractor.rs      # 槽位提取
│
├── disambiguator/             # 新增：澄清模块
│   ├── mod.rs
│   ├── strategy.rs            # 澄清策略
│   └── generator.rs           # 问题生成
│
├── flow/                      # 新增：Flow 管理
│   ├── mod.rs
│   ├── manager.rs
│   ├── types.rs               # FlowState 定义
│   └── lifecycle.rs           # 生命周期管理
│
├── effects/                   # 新增：Effects 层
│   ├── mod.rs
│   ├── manager.rs
│   ├── types.rs               # Effect 定义
│   ├── executor.rs            # 执行器
│   └── rollback.rs            # 回滚
│
├── confirmation/              # 新增：确认策略
│   ├── mod.rs
│   ├── policy.rs              # 风险分级
│   └── generator.rs           # 确认消息生成
│
├── session/                   # 修改：升级为 SessionState
│   ├── mod.rs
│   ├── manager.rs
│   └── types.rs               # 新增 FSM 状态字段
│
└── intent/                    # 保留：向后兼容
    └── ...
```

---

## 11. 附录：调试与可观测性

### 11.1 Trace 日志格式

```json
{
  "trace_id": "abc123",
  "session_id": "sess_001",
  "timestamp": "2026-01-04T10:30:00Z",
  "events": [
    {
      "event": "user_input",
      "data": { "input": "一会跑步" }
    },
    {
      "event": "intent_classified",
      "data": {
        "domain": "Task",
        "action": "Create",
        "confidence": 0.68,
        "needs_disambiguation": true,
        "reasons": ["confidence_low", "time_slot_missing"]
      }
    },
    {
      "event": "fsm_transition",
      "data": {
        "from": "IntentClassify",
        "to": "Disambiguate",
        "guard": "needs_clarification"
      }
    },
    {
      "event": "clarification_sent",
      "data": {
        "question": "要把「跑步」创建成任务吗？",
        "options": ["创建任务", "仅记录", "不用"]
      }
    }
  ]
}
```

### 11.2 健康检查端点

```rust
/// 状态机健康检查
#[get("/api/health/fsm")]
pub async fn fsm_health() -> Json<FsmHealth> {
    Json(FsmHealth {
        active_sessions: session_manager.count_active().await,
        active_flows: flow_manager.count_active().await,
        pending_effects: effects_manager.count_pending().await,
        fsm_state_distribution: session_manager.state_distribution().await,
    })
}
```

---

## 12. 总结

本设计通过引入 **6 状态对话状态机 + 3 状态域 + Effects 层**，解决 HyperAssist 当前的"不连贯性"问题：

| 问题 | 解决方案 | 验证方式 |
|-----|---------|---------|
| 对话状态与任务状态脱节 | FSM + Guard 条件 | 状态转换 trace |
| AI 角色混用 | 明确的 Intent Domain | 意图分类日志 |
| 系统行为不可预测 | 澄清策略 + 风险分级确认 | 用户交互测试 |
| 流程粘连 | FlowState + TTL/cancel/step_back | 流程生命周期测试 |
| 写入无法追溯 | Effects 层 + 审计日志 | rollback 测试 |

**核心原则**：

> **LLM 只做"方案"，不做"事实写入"**  
> **状态机驱动 LLM，而不是 LLM 输出驱动 UI 行为**

---

*文档结束*


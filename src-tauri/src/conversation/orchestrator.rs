//! Orchestrator 中控编排器
//!
//! 状态机驱动的对话处理核心

use std::sync::Arc;
use tokio::sync::RwLock;
use serde::{Deserialize, Serialize};

use super::fsm::{ConversationFsm, FsmEvent};
use super::guard::{CancelGuard, ConfirmationPolicy};
use super::types::*;
use crate::error::{AppError, AppResult};
use crate::session::SessionManager;
use crate::intent_v2::IntentClassifierV2;
use crate::disambiguator::{QuestionGenerator, DisambiguationStrategy};
use crate::effects::{Effect, EffectOperation, EffectsManager};
use crate::flow::FlowManager;

/// Orchestrator 配置
#[derive(Debug, Clone)]
pub struct OrchestratorConfig {
    /// Flow 默认过期时间（秒）
    pub flow_ttl_seconds: u64,
    /// 是否启用风险确认
    pub enable_risk_confirmation: bool,
    /// 最大澄清轮次
    pub max_clarification_rounds: u32,
}

impl Default for OrchestratorConfig {
    fn default() -> Self {
        Self {
            flow_ttl_seconds: 600, // 10 分钟
            enable_risk_confirmation: true,
            max_clarification_rounds: 3,
        }
    }
}

/// Orchestrator 状态（每个 Session 一个）
#[derive(Debug, Clone)]
pub struct OrchestratorState {
    /// Session ID
    pub session_id: String,
    /// 状态机
    pub fsm: ConversationFsm,
    /// 当前意图
    pub current_intent: Option<IntentV2>,
    /// 澄清轮次计数
    pub clarification_count: u32,
    /// 待确认的 Effects
    pub pending_effects: Vec<String>,
}

impl Default for OrchestratorState {
    fn default() -> Self {
        Self {
            session_id: String::new(),
            fsm: ConversationFsm::new(),
            current_intent: None,
            clarification_count: 0,
            pending_effects: Vec::new(),
        }
    }
}

impl OrchestratorState {
    pub fn new(session_id: &str) -> Self {
        Self {
            session_id: session_id.to_string(),
            ..Default::default()
        }
    }
}

/// 中控编排器
pub struct Orchestrator {
    /// Session 管理器
    session_manager: Arc<SessionManager>,
    /// 配置
    config: OrchestratorConfig,
    /// 状态缓存（session_id -> state）
    states: RwLock<std::collections::HashMap<String, OrchestratorState>>,
    /// 意图分类器
    classifier: IntentClassifierV2,
    /// Effects 管理器（可选）
    effects_manager: Option<Arc<EffectsManager>>,
    /// Flow 管理器（可选）
    flow_manager: Option<Arc<FlowManager>>,
}

impl Orchestrator {
    pub fn new(session_manager: Arc<SessionManager>) -> Self {
        Self {
            session_manager,
            config: OrchestratorConfig::default(),
            states: RwLock::new(std::collections::HashMap::new()),
            classifier: IntentClassifierV2::new(),
            effects_manager: None,
            flow_manager: None,
        }
    }

    pub fn with_config(session_manager: Arc<SessionManager>, config: OrchestratorConfig) -> Self {
        Self {
            session_manager,
            config,
            states: RwLock::new(std::collections::HashMap::new()),
            classifier: IntentClassifierV2::new(),
            effects_manager: None,
            flow_manager: None,
        }
    }

    /// 使用管理器创建 Orchestrator
    pub fn with_managers(
        session_manager: Arc<SessionManager>,
        effects_manager: Arc<EffectsManager>,
        flow_manager: Arc<FlowManager>,
    ) -> Self {
        Self {
            session_manager,
            config: OrchestratorConfig::default(),
            states: RwLock::new(std::collections::HashMap::new()),
            classifier: IntentClassifierV2::new(),
            effects_manager: Some(effects_manager),
            flow_manager: Some(flow_manager),
        }
    }

    /// 处理用户输入（主入口）
    pub async fn process(
        &self,
        session_id: &str,
        input: &str,
    ) -> AppResult<OrchestratorResponse> {
        // 1. 获取或创建 Orchestrator 状态
        let mut state = self.get_or_create_state(session_id).await;

        // 2. 检查取消命令（全局处理）
        if CancelGuard::is_cancel_command(input) {
            return self.handle_cancel(&mut state, session_id).await;
        }

        // 3. 检查当前状态是否可以接受输入
        if !state.fsm.can_accept_input() {
            return Err(AppError::InvalidState(format!(
                "当前状态 {:?} 不能接受输入",
                state.fsm.current_state
            )));
        }

        // 4. 根据当前状态分发处理
        let response = match state.fsm.current_state {
            ConversationState::Idle => self.handle_idle(&mut state, input).await,
            ConversationState::Disambiguate => {
                self.handle_disambiguate(&mut state, input).await
            }
            ConversationState::Confirm => self.handle_confirm(&mut state, input).await,
            _ => Err(AppError::InvalidState(format!(
                "未处理的状态: {:?}",
                state.fsm.current_state
            ))),
        };

        // 5. 保存状态
        self.save_state(session_id, state).await;

        response
    }

    /// 获取或创建 Orchestrator 状态
    async fn get_or_create_state(&self, session_id: &str) -> OrchestratorState {
        let mut states = self.states.write().await;
        states
            .entry(session_id.to_string())
            .or_insert_with(|| OrchestratorState::new(session_id))
            .clone()
    }

    /// 保存状态
    async fn save_state(&self, session_id: &str, state: OrchestratorState) {
        let mut states = self.states.write().await;
        states.insert(session_id.to_string(), state);
    }

    /// 处理 IDLE 状态的输入
    async fn handle_idle(
        &self,
        state: &mut OrchestratorState,
        input: &str,
    ) -> AppResult<OrchestratorResponse> {
        // 转换到 IntentClassify
        let context = self.make_context(state);
        state.fsm.transition(FsmEvent::UserInput(input.to_string()), None, &context);

        // 执行意图分类
        self.do_intent_classify(state, input).await
    }

    /// 执行意图分类
    async fn do_intent_classify(
        &self,
        state: &mut OrchestratorState,
        input: &str,
    ) -> AppResult<OrchestratorResponse> {
        // 使用真实的意图分类器
        let intent = self.classifier.classify(input, None).await?;

        let context = self.make_context(state);
        state.current_intent = Some(intent.clone());

        // 应用状态转换
        let transition = state.fsm.transition(
            FsmEvent::IntentClassified(intent.clone()),
            Some(&intent),
            &context,
        );

        match state.fsm.current_state {
            ConversationState::Disambiguate => {
                // 创建 Flow 以跟踪澄清过程
                if let Some(flow_manager) = &self.flow_manager {
                    let _ = flow_manager.create_flow_from_intent(&state.session_id, &intent).await;
                }
                
                // 生成澄清问题
                let clarification = self.generate_clarification(&intent)?;
                state.clarification_count += 1;
                Ok(OrchestratorResponse::clarification(clarification))
            }
            ConversationState::Plan => {
                // 继续执行计划
                self.do_plan_and_execute(state).await
            }
            ConversationState::Idle => {
                // 纯对话
                Ok(OrchestratorResponse::chat(&self.generate_chat_response(&intent)))
            }
            _ => Err(AppError::InvalidState(format!(
                "意外的状态转换: {:?}",
                transition
            ))),
        }
    }

    /// 处理澄清状态的输入
    async fn handle_disambiguate(
        &self,
        state: &mut OrchestratorState,
        input: &str,
    ) -> AppResult<OrchestratorResponse> {
        // 检查是否超过最大澄清轮次
        if state.clarification_count >= self.config.max_clarification_rounds {
            let context = self.make_context(state);
            state.fsm.transition(FsmEvent::Timeout, None, &context);
            
            // 取消活跃的 Flow
            if let Some(flow_manager) = &self.flow_manager {
                if let Ok(Some(flow)) = flow_manager.get_active_flow(&state.session_id).await {
                    let _ = flow_manager.cancel_flow(&flow.flow_id).await;
                }
            }
            
            return Ok(OrchestratorResponse::Cancelled {
                message: "澄清次数过多，已取消操作".to_string(),
            });
        }

        // 处理用户回复
        let context = self.make_context(state);
        state.fsm.transition(FsmEvent::UserClarified(input.to_string()), None, &context);

        // 更新 Flow 中的澄清计数
        if let Some(flow_manager) = &self.flow_manager {
            if let Ok(Some(flow)) = flow_manager.get_active_flow(&state.session_id).await {
                let _ = flow_manager.increment_clarification(&flow.flow_id).await;
            }
        }

        // 用澄清后的信息重新分类
        let enriched_input = self.enrich_input_with_clarification(state, input);
        self.do_intent_classify(state, &enriched_input).await
    }

    /// 处理确认状态的输入
    async fn handle_confirm(
        &self,
        state: &mut OrchestratorState,
        input: &str,
    ) -> AppResult<OrchestratorResponse> {
        let context = self.make_context(state);

        if CancelGuard::is_confirm_command(input) {
            // 用户确认
            state.fsm.transition(FsmEvent::UserConfirmed, None, &context);

            // 执行待确认的 effects
            let session_id = state.session_id.clone();
            let result = self.apply_pending_effects(state, &session_id).await?;
            return Ok(OrchestratorResponse::ExecutionResult {
                success: true,
                message: result,
                effects: state.pending_effects.drain(..).collect(),
            });
        }

        if CancelGuard::is_modify_command(input) {
            // 用户要修改
            state.fsm.transition(FsmEvent::UserModify, None, &context);
            
            if let Some(intent) = &state.current_intent {
                let clarification = self.generate_modification_prompt(intent)?;
                return Ok(OrchestratorResponse::clarification(clarification));
            }
        }

        // 新的输入，开始新流程
        state.fsm.transition(FsmEvent::UserInput(input.to_string()), None, &context);
        self.do_intent_classify(state, input).await
    }

    /// 处理取消
    async fn handle_cancel(
        &self,
        state: &mut OrchestratorState,
        session_id: &str,
    ) -> AppResult<OrchestratorResponse> {
        let context = self.make_context(state);
        state.fsm.transition(FsmEvent::UserCancelled, None, &context);
        state.current_intent = None;
        state.clarification_count = 0;
        state.pending_effects.clear();

        // 取消活跃的 Flow
        if let Some(flow_manager) = &self.flow_manager {
            if let Ok(Some(flow)) = flow_manager.get_active_flow(session_id).await {
                let _ = flow_manager.cancel_flow(&flow.flow_id).await;
            }
        }
        
        // 清理待执行的 Effects
        if let Some(effects_manager) = &self.effects_manager {
            effects_manager.clear_pending(session_id).await;
        }

        Ok(OrchestratorResponse::cancelled())
    }

    /// 执行计划和 Effects
    async fn do_plan_and_execute(
        &self,
        state: &mut OrchestratorState,
    ) -> AppResult<OrchestratorResponse> {
        let intent = state.current_intent.as_ref().ok_or(AppError::InvalidState(
            "do_plan_and_execute: 没有当前意图".to_string(),
        ))?;

        let context = self.make_context(state);

        // 评估风险
        let risk = ConfirmationPolicy::assess_risk(intent, &context);

        if self.config.enable_risk_confirmation && ConfirmationPolicy::requires_confirmation(risk) {
            // 需要确认
            let summary = self.generate_effect_summary(intent);
            let confirmation = ConfirmationPolicy::generate_confirmation_message(intent, risk, &summary);

            // 记录待确认的 effects
            state.pending_effects = vec![summary.clone()];

            // 转换到 Confirm 状态
            state.fsm.transition(FsmEvent::PlanReady, None, &context);
            state.fsm.current_state = ConversationState::Confirm; // 强制设置

            return Ok(OrchestratorResponse::ConfirmationRequired {
                confirmation,
                pending_effects: state.pending_effects.clone(),
            });
        }

        // 直接执行
        state.fsm.transition(FsmEvent::PlanReady, None, &context);
        state.fsm.transition(FsmEvent::EffectsApplied, None, &context);

        let session_id = state.session_id.clone();
        let result = self.execute_intent(intent, &session_id).await?;

        // 完成活跃的 Flow
        if let Some(flow_manager) = &self.flow_manager {
            if let Ok(Some(flow)) = flow_manager.get_active_flow(&session_id).await {
                let _ = flow_manager.complete_flow(&flow.flow_id).await;
            }
        }

        Ok(OrchestratorResponse::ExecutionResult {
            success: true,
            message: result,
            effects: vec![],
        })
    }

    // ========================================================================
    // 辅助方法
    // ========================================================================

    fn make_context(&self, state: &OrchestratorState) -> SessionContext {
        SessionContext {
            session_id: String::new(),
            mode: SessionMode::Chat,
            fsm_state: state.fsm.current_state,
            has_active_flow: false,
            list_context_type: None,
        }
    }

    /// 生成澄清问题
    fn generate_clarification(&self, intent: &IntentV2) -> AppResult<ClarificationRequest> {
        // 使用 DisambiguationStrategy 确定澄清类型
        let strategy = DisambiguationStrategy::new();
        let clarification_type = strategy.determine_clarification_type(intent)
            .ok_or_else(|| AppError::Internal("无法确定澄清类型".to_string()))?;
        
        // 使用 QuestionGenerator 生成澄清问题
        Ok(QuestionGenerator::generate(intent, &clarification_type))
    }

    /// 生成修改提示
    fn generate_modification_prompt(&self, intent: &IntentV2) -> AppResult<ClarificationRequest> {
        Ok(ClarificationRequest {
            question: "您想修改什么？".to_string(),
            options: intent
                .slots
                .keys()
                .map(|k| ClarificationOption {
                    label: k.clone(),
                    value: k.clone(),
                    is_default: false,
                })
                .collect(),
            default_option: None,
            timeout_action: ClarificationTimeout::Cancel,
        })
    }

    /// 提取关键内容
    fn extract_key_content(&self, input: &str) -> String {
        input
            .replace("一会", "")
            .replace("等会", "")
            .replace("待会", "")
            .trim()
            .to_string()
    }

    /// 用澄清信息丰富输入
    fn enrich_input_with_clarification(&self, state: &OrchestratorState, input: &str) -> String {
        if let Some(intent) = &state.current_intent {
            // 如果用户选择了创建任务
            if input.contains("创建") || input == "是" || input == "好" {
                return format!("创建任务 {}", self.extract_key_content(&intent.original_input));
            }
        }
        input.to_string()
    }

    /// 生成聊天回复
    fn generate_chat_response(&self, intent: &IntentV2) -> String {
        format!("我理解你说的是：{}", intent.original_input)
    }

    /// 生成 Effect 摘要
    fn generate_effect_summary(&self, intent: &IntentV2) -> String {
        match (&intent.domain, &intent.action) {
            (IntentDomain::Task, IntentAction::Create) => {
                let title = intent
                    .slots
                    .get("title")
                    .map(|s| s.value.as_str().unwrap_or(""))
                    .unwrap_or("未知");
                format!("创建任务「{}」", title)
            }
            (IntentDomain::Task, IntentAction::Delete) => "删除任务".to_string(),
            (IntentDomain::Task, IntentAction::Complete) => "完成任务".to_string(),
            _ => "执行操作".to_string(),
        }
    }

    /// 执行意图
    async fn execute_intent(&self, intent: &IntentV2, session_id: &str) -> AppResult<String> {
        // 如果有 EffectsManager，使用它执行
        if let Some(effects_manager) = &self.effects_manager {
            let mut effect = self.create_effect_from_intent(intent, session_id);
            
            // 如果需要确认，先添加到待执行列表
            if effect.requires_confirmation && !effect.user_confirmed {
                effects_manager.add_pending(session_id, effect).await;
                return Ok("需要确认后执行".to_string());
            }
            
            // 直接执行
            let result = effects_manager.apply(&mut effect).await?;
            Ok(result.message)
        } else {
            // 模拟执行（向后兼容）
            Ok(format!(
                "已执行：{:?} {:?}",
                intent.domain, intent.action
            ))
        }
    }

    /// 从意图创建 Effect
    fn create_effect_from_intent(&self, intent: &IntentV2, session_id: &str) -> Effect {
        let operation = match intent.action {
            IntentAction::Create => EffectOperation::Create,
            IntentAction::Delete => EffectOperation::Delete,
            IntentAction::Complete => EffectOperation::Complete,
            IntentAction::Update | IntentAction::Query | IntentAction::List | IntentAction::Snooze | IntentAction::None => EffectOperation::Update,
        };

        let resource_type = match intent.domain {
            IntentDomain::Task => "task",
            IntentDomain::Entry | IntentDomain::Note => "entry",
            IntentDomain::Calendar => "calendar_event",
            IntentDomain::Search | IntentDomain::Chat | IntentDomain::System | IntentDomain::Device | IntentDomain::Unknown => "system",
        };

        let data = serde_json::json!({
            "slots": intent.slots,
            "original_input": intent.original_input,
        });

        let trace_id = uuid::Uuid::new_v4().to_string();
        let plan_id = uuid::Uuid::new_v4().to_string();

        let mut effect = Effect::new(
            &plan_id,
            &trace_id,
            session_id,
            operation,
            resource_type,
            data,
        );

        // 高风险操作需要确认
        let risk = ConfirmationPolicy::assess_risk(intent, &self.make_default_context());
        if ConfirmationPolicy::requires_confirmation(risk) {
            effect = effect.with_confirmation_required();
        }

        effect
    }

    fn make_default_context(&self) -> SessionContext {
        SessionContext {
            session_id: String::new(),
            mode: SessionMode::Chat,
            fsm_state: ConversationState::Idle,
            has_active_flow: false,
            list_context_type: None,
        }
    }

    /// 应用待确认的 Effects
    async fn apply_pending_effects(&self, state: &mut OrchestratorState, session_id: &str) -> AppResult<String> {
        if let Some(effects_manager) = &self.effects_manager {
            // 确认所有待执行的 Effects
            effects_manager.confirm_all(session_id).await?;
            
            // 批量执行
            let results = effects_manager.apply_batch(session_id).await?;
            
            let success_count = results.iter().filter(|r| r.success).count();
            let messages: Vec<_> = results.iter().map(|r| r.message.clone()).collect();
            
            Ok(format!("已执行 {} 个操作: {}", success_count, messages.join(", ")))
        } else if let Some(intent) = &state.current_intent {
            self.execute_intent(intent, session_id).await
        } else {
            Ok("已确认".to_string())
        }
    }

    /// 获取当前 FSM 状态（用于调试/UI）
    pub async fn get_fsm_state(&self, session_id: &str) -> Option<ConversationState> {
        let states = self.states.read().await;
        states.get(session_id).map(|s| s.fsm.current_state)
    }

    // ========================================================================
    // P0-2: 纯读方法（零副作用）
    // ========================================================================

    /// 仅分类意图，不执行任何副作用（纯读操作）
    ///
    /// 用于 FSM 的 classify_intent API，确保分类阶段不会触发任何写操作。
    /// 返回分类结果，包括：
    /// - 意图识别结果
    /// - 是否需要澄清
    /// - 澄清问题（如果需要）
    /// - 风险评估
    pub async fn classify_only(
        &self,
        session_id: &str,
        input: &str,
    ) -> AppResult<ClassifyOnlyResult> {
        // 1. 检查取消命令
        if CancelGuard::is_cancel_command(input) {
            return Ok(ClassifyOnlyResult::Cancelled {
                message: "用户取消".to_string(),
            });
        }

        // 2. 执行意图分类（纯读操作）
        let intent = self.classifier.classify(input, None).await?;

        // 3. 创建临时上下文用于评估（不修改状态）
        let temp_context = SessionContext {
            session_id: session_id.to_string(),
            mode: SessionMode::Chat,
            fsm_state: ConversationState::Idle,
            has_active_flow: false,
            list_context_type: None,
        };

        // 4. 检查是否需要澄清
        if intent.needs_disambiguation || intent.confidence < 0.7 {
            let clarification = self.generate_clarification(&intent)?;
            return Ok(ClassifyOnlyResult::NeedsClarification {
                intent: intent.clone(),
                clarification,
                confidence: intent.confidence,
            });
        }

        // 5. 评估风险（不执行）
        let risk = ConfirmationPolicy::assess_risk(&intent, &temp_context);
        let requires_confirmation = ConfirmationPolicy::requires_confirmation(risk);

        // 6. 判断是否是对话类型
        if intent.action == IntentAction::None || intent.domain == IntentDomain::Chat {
            return Ok(ClassifyOnlyResult::Chat {
                intent,
                suggested_response: None,
            });
        }

        // 7. 返回可执行的意图
        Ok(ClassifyOnlyResult::Ready {
            intent,
            risk_level: risk,
            requires_confirmation,
            effect_summary: None,
        })
    }

    /// 执行已分类的意图（仅在 classify_only 返回 Ready 后调用）
    ///
    /// 前置条件：
    /// - 意图已通过 classify_only 分类
    /// - 如果需要确认，confirmed 必须为 true
    pub async fn execute_classified(
        &self,
        session_id: &str,
        intent: &IntentV2,
        confirmed: bool,
    ) -> AppResult<OrchestratorResponse> {
        // 1. 评估风险
        let context = SessionContext {
            session_id: session_id.to_string(),
            mode: SessionMode::Chat,
            fsm_state: ConversationState::Idle,
            has_active_flow: false,
            list_context_type: None,
        };
        let risk = ConfirmationPolicy::assess_risk(intent, &context);

        // 2. 检查确认状态
        if self.config.enable_risk_confirmation && ConfirmationPolicy::requires_confirmation(risk) {
            if !confirmed {
                let summary = self.generate_effect_summary(intent);
                let confirmation = ConfirmationPolicy::generate_confirmation_message(intent, risk, &summary);
                return Ok(OrchestratorResponse::ConfirmationRequired {
                    confirmation,
                    pending_effects: vec![summary],
                });
            }
        }

        // 3. 执行意图
        let result = self.execute_intent(intent, session_id).await?;

        // 4. 完成活跃的 Flow（如果有）
        if let Some(flow_manager) = &self.flow_manager {
            if let Ok(Some(flow)) = flow_manager.get_active_flow(session_id).await {
                let _ = flow_manager.complete_flow(&flow.flow_id).await;
            }
        }

        Ok(OrchestratorResponse::ExecutionResult {
            success: true,
            message: result,
            effects: vec![],
        })
    }
}

/// classify_only 的返回类型
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClassifyOnlyResult {
    /// 意图已就绪，可以执行
    Ready {
        intent: IntentV2,
        risk_level: RiskLevel,
        requires_confirmation: bool,
        effect_summary: Option<String>,
    },
    /// 需要澄清
    NeedsClarification {
        intent: IntentV2,
        clarification: ClarificationRequest,
        confidence: f32,
    },
    /// 纯对话
    Chat {
        intent: IntentV2,
        suggested_response: Option<String>,
    },
    /// 已取消
    Cancelled {
        message: String,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn make_orchestrator() -> Orchestrator {
        let session_manager = Arc::new(SessionManager::new());
        Orchestrator::new(session_manager)
    }

    #[tokio::test]
    async fn test_explicit_command() {
        let orchestrator = make_orchestrator().await;

        let response = orchestrator
            .process("test_session", "创建任务 跑步")
            .await
            .unwrap();

        // 高置信度命令应该直接执行或请求确认
        match response {
            OrchestratorResponse::ConfirmationRequired { .. } => {
                // 需要确认
            }
            OrchestratorResponse::ExecutionResult { success, .. } => {
                assert!(success);
            }
            _ => panic!("Unexpected response: {:?}", response),
        }
    }

    #[tokio::test]
    async fn test_ambiguous_statement() {
        let orchestrator = make_orchestrator().await;

        let response = orchestrator
            .process("test_session", "一会跑步")
            .await
            .unwrap();

        // 模糊陈述句应该触发澄清
        match response {
            OrchestratorResponse::Clarification { request } => {
                assert!(request.question.contains("创建成任务"));
            }
            _ => panic!("Expected clarification, got: {:?}", response),
        }
    }

    #[tokio::test]
    async fn test_cancel() {
        let orchestrator = make_orchestrator().await;

        // 先触发一个需要澄清的状态
        let _ = orchestrator.process("test_session", "一会跑步").await;

        // 然后取消
        let response = orchestrator.process("test_session", "算了").await.unwrap();

        match response {
            OrchestratorResponse::Cancelled { .. } => {
                // 正确
            }
            _ => panic!("Expected cancelled, got: {:?}", response),
        }
    }
}


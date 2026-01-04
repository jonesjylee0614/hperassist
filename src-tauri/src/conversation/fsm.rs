//! 状态机核心实现

use super::types::*;
use super::guard::{CancelGuard, ConfirmationPolicy, DisambiguateGuard};

/// 状态机转换事件
#[derive(Debug, Clone)]
pub enum FsmEvent {
    /// 用户输入
    UserInput(String),
    /// 意图分类完成
    IntentClassified(IntentV2),
    /// 用户澄清回复
    UserClarified(String),
    /// 计划生成完成
    PlanReady,
    /// 计划生成失败
    PlanFailed(String),
    /// Effects 应用完成
    EffectsApplied,
    /// Effects 应用失败
    EffectsFailed(String),
    /// 用户确认
    UserConfirmed,
    /// 用户取消
    UserCancelled,
    /// 用户要修改
    UserModify,
    /// 超时
    Timeout,
}

/// 状态转换结果
#[derive(Debug, Clone)]
pub struct FsmTransition {
    /// 源状态
    pub from: ConversationState,
    /// 目标状态
    pub to: ConversationState,
    /// 转换事件
    pub event: FsmEvent,
    /// Guard 条件名称
    pub guard: Option<String>,
    /// 是否允许转换
    pub allowed: bool,
    /// 拒绝原因（如果不允许）
    pub rejection_reason: Option<String>,
}

/// 对话状态机
#[derive(Debug, Clone)]
pub struct ConversationFsm {
    /// 当前状态
    pub current_state: ConversationState,
    /// 上一状态（用于 back）
    pub previous_state: Option<ConversationState>,
    /// 转换历史
    pub transition_history: Vec<FsmTransition>,
}

impl Default for ConversationFsm {
    fn default() -> Self {
        Self::new()
    }
}

impl ConversationFsm {
    pub fn new() -> Self {
        Self {
            current_state: ConversationState::Idle,
            previous_state: None,
            transition_history: Vec::new(),
        }
    }

    /// 尝试状态转换
    pub fn transition(
        &mut self,
        event: FsmEvent,
        intent: Option<&IntentV2>,
        context: &SessionContext,
    ) -> FsmTransition {
        let from = self.current_state;
        let (to, guard, allowed, reason) = self.compute_transition(&event, intent, context);

        let transition = FsmTransition {
            from,
            to,
            event,
            guard,
            allowed,
            rejection_reason: reason,
        };

        if allowed {
            self.previous_state = Some(from);
            self.current_state = to;
        }

        // 记录历史（最多保留 50 条）
        self.transition_history.push(transition.clone());
        if self.transition_history.len() > 50 {
            self.transition_history.remove(0);
        }

        transition
    }

    /// 计算状态转换
    fn compute_transition(
        &self,
        event: &FsmEvent,
        intent: Option<&IntentV2>,
        context: &SessionContext,
    ) -> (ConversationState, Option<String>, bool, Option<String>) {
        match (&self.current_state, event) {
            // === IDLE 状态 ===
            (ConversationState::Idle, FsmEvent::UserInput(input)) => {
                // 检查取消命令（在 IDLE 时是无效的，但不阻塞）
                if CancelGuard::is_cancel_command(input) {
                    return (ConversationState::Idle, None, true, None);
                }
                (
                    ConversationState::IntentClassify,
                    None,
                    true,
                    None,
                )
            }

            // === IntentClassify 状态 ===
            (ConversationState::IntentClassify, FsmEvent::IntentClassified(intent)) => {
                // 检查 Guard 条件
                if DisambiguateGuard::needs_clarification(intent, context) {
                    return (
                        ConversationState::Disambiguate,
                        Some("needs_clarification".to_string()),
                        true,
                        None,
                    );
                }

                if DisambiguateGuard::can_execute_directly(intent) {
                    return (
                        ConversationState::Plan,
                        Some("can_execute_directly".to_string()),
                        true,
                        None,
                    );
                }

                // 默认：纯对话，回到 IDLE
                (
                    ConversationState::Idle,
                    Some("pure_chat".to_string()),
                    true,
                    None,
                )
            }

            // === Disambiguate 状态 ===
            (ConversationState::Disambiguate, FsmEvent::UserClarified(_)) => {
                // 重新分类
                (
                    ConversationState::IntentClassify,
                    Some("user_clarified".to_string()),
                    true,
                    None,
                )
            }
            (ConversationState::Disambiguate, FsmEvent::UserCancelled) => {
                (ConversationState::Idle, Some("user_cancelled".to_string()), true, None)
            }
            (ConversationState::Disambiguate, FsmEvent::Timeout) => {
                (ConversationState::Idle, Some("timeout".to_string()), true, None)
            }

            // === Plan 状态 ===
            (ConversationState::Plan, FsmEvent::PlanReady) => {
                (ConversationState::Execute, Some("plan_ready".to_string()), true, None)
            }
            (ConversationState::Plan, FsmEvent::PlanFailed(reason)) => {
                (
                    ConversationState::Confirm,
                    Some("plan_failed".to_string()),
                    true,
                    Some(reason.clone()),
                )
            }

            // === Execute 状态 ===
            (ConversationState::Execute, FsmEvent::EffectsApplied) => {
                (ConversationState::Confirm, Some("effects_applied".to_string()), true, None)
            }
            (ConversationState::Execute, FsmEvent::EffectsFailed(reason)) => {
                (
                    ConversationState::Confirm,
                    Some("effects_failed".to_string()),
                    true,
                    Some(reason.clone()),
                )
            }

            // === Confirm 状态 ===
            (ConversationState::Confirm, FsmEvent::UserConfirmed) => {
                // 如果有待确认的 effects，先执行
                // 这里简化处理，直接回到 IDLE
                (ConversationState::Idle, Some("user_confirmed".to_string()), true, None)
            }
            (ConversationState::Confirm, FsmEvent::UserCancelled) => {
                (ConversationState::Idle, Some("user_cancelled".to_string()), true, None)
            }
            (ConversationState::Confirm, FsmEvent::UserModify) => {
                (
                    ConversationState::Disambiguate,
                    Some("user_modify".to_string()),
                    true,
                    None,
                )
            }
            (ConversationState::Confirm, FsmEvent::UserInput(_)) => {
                // 新输入，自动确认上一次操作，开始新流程
                (
                    ConversationState::IntentClassify,
                    Some("new_input".to_string()),
                    true,
                    None,
                )
            }

            // === 全局取消（任意状态） ===
            (_, FsmEvent::UserCancelled) => {
                (ConversationState::Idle, Some("global_cancel".to_string()), true, None)
            }

            // === 全局超时（任意状态） ===
            (_, FsmEvent::Timeout) => {
                (ConversationState::Idle, Some("global_timeout".to_string()), true, None)
            }

            // === 默认：不允许的转换 ===
            _ => {
                (
                    self.current_state,
                    None,
                    false,
                    Some(format!(
                        "Invalid transition from {:?} with event {:?}",
                        self.current_state, event
                    )),
                )
            }
        }
    }

    /// 检查是否可以接受用户输入
    pub fn can_accept_input(&self) -> bool {
        matches!(
            self.current_state,
            ConversationState::Idle
                | ConversationState::Disambiguate
                | ConversationState::Confirm
        )
    }

    /// 强制重置到 IDLE
    pub fn reset(&mut self) {
        self.previous_state = Some(self.current_state);
        self.current_state = ConversationState::Idle;
    }

    /// 回退到上一状态
    pub fn back(&mut self) -> bool {
        if let Some(prev) = self.previous_state.take() {
            self.current_state = prev;
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_context() -> SessionContext {
        SessionContext {
            session_id: "test".to_string(),
            mode: SessionMode::Chat,
            fsm_state: ConversationState::Idle,
            has_active_flow: false,
            list_context_type: None,
        }
    }

    fn make_intent(confidence: f32, action: IntentAction, domain: IntentDomain) -> IntentV2 {
        IntentV2 {
            confidence,
            action,
            domain,
            ..Default::default()
        }
    }

    #[test]
    fn test_idle_to_intent_classify() {
        let mut fsm = ConversationFsm::new();
        let context = make_context();

        let transition = fsm.transition(
            FsmEvent::UserInput("创建任务 跑步".to_string()),
            None,
            &context,
        );

        assert!(transition.allowed);
        assert_eq!(transition.to, ConversationState::IntentClassify);
        assert_eq!(fsm.current_state, ConversationState::IntentClassify);
    }

    #[test]
    fn test_intent_classify_to_disambiguate() {
        let mut fsm = ConversationFsm::new();
        fsm.current_state = ConversationState::IntentClassify;

        let context = make_context();
        let intent = make_intent(0.5, IntentAction::Create, IntentDomain::Task);

        let transition = fsm.transition(
            FsmEvent::IntentClassified(intent),
            None,
            &context,
        );

        assert!(transition.allowed);
        assert_eq!(transition.to, ConversationState::Disambiguate);
        assert_eq!(transition.guard, Some("needs_clarification".to_string()));
    }

    #[test]
    fn test_intent_classify_to_plan() {
        let mut fsm = ConversationFsm::new();
        fsm.current_state = ConversationState::IntentClassify;

        let context = make_context();
        let intent = make_intent(0.95, IntentAction::List, IntentDomain::Task);

        let transition = fsm.transition(
            FsmEvent::IntentClassified(intent),
            None,
            &context,
        );

        assert!(transition.allowed);
        assert_eq!(transition.to, ConversationState::Plan);
        assert_eq!(transition.guard, Some("can_execute_directly".to_string()));
    }

    #[test]
    fn test_global_cancel() {
        let mut fsm = ConversationFsm::new();
        fsm.current_state = ConversationState::Disambiguate;

        let context = make_context();

        let transition = fsm.transition(FsmEvent::UserCancelled, None, &context);

        assert!(transition.allowed);
        assert_eq!(transition.to, ConversationState::Idle);
        assert_eq!(transition.guard, Some("user_cancelled".to_string()));
    }

    #[test]
    fn test_back() {
        let mut fsm = ConversationFsm::new();
        fsm.current_state = ConversationState::Disambiguate;
        fsm.previous_state = Some(ConversationState::IntentClassify);

        assert!(fsm.back());
        assert_eq!(fsm.current_state, ConversationState::IntentClassify);
    }

    #[test]
    fn test_can_accept_input() {
        let fsm = ConversationFsm::new();
        assert!(fsm.can_accept_input());

        let mut fsm2 = ConversationFsm::new();
        fsm2.current_state = ConversationState::Execute;
        assert!(!fsm2.can_accept_input());
    }
}


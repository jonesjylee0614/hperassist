//! 策略规则定义

use super::actions::PolicyAction;
use super::engine::PolicyDecision;
use crate::security::SecurityLevel;

/// 策略规则
pub struct PolicyRule {
    pub action: Option<PolicyAction>,
    pub security_level: Option<SecurityLevel>,
    pub decision: PolicyDecision,
}

impl PolicyRule {
    /// 默认规则集
    pub fn default_rules() -> Vec<Self> {
        vec![
            // L3 禁止外发
            PolicyRule {
                action: Some(PolicyAction::Sync),
                security_level: Some(SecurityLevel::Airgapped),
                decision: PolicyDecision::Deny,
            },
            PolicyRule {
                action: Some(PolicyAction::SendToCloudLLM),
                security_level: Some(SecurityLevel::Airgapped),
                decision: PolicyDecision::Deny,
            },
            // L2 云端 LLM 需确认
            PolicyRule {
                action: Some(PolicyAction::SendToCloudLLM),
                security_level: Some(SecurityLevel::Secret),
                decision: PolicyDecision::Confirm,
            },
        ]
    }

    /// 检查规则是否匹配
    pub fn matches(&self, action: &PolicyAction, level: &SecurityLevel) -> bool {
        let action_match = self.action.as_ref().map_or(true, |a| a == action);
        let level_match = self.security_level.as_ref().map_or(true, |l| l == level);
        action_match && level_match
    }
}


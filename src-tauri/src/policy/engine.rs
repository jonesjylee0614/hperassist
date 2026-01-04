//! 策略决策引擎

use super::actions::PolicyAction;
use super::rules::PolicyRule;
use crate::security::SecurityLevel;

/// 策略决策结果
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PolicyDecision {
    Allow,
    Deny,
    Confirm,
    Grant,
}

/// 策略引擎
pub struct PolicyEngine {
    rules: Vec<PolicyRule>,
}

impl PolicyEngine {
    pub fn new() -> Self {
        Self {
            rules: PolicyRule::default_rules(),
        }
    }

    /// 检查策略
    pub fn check(
        &self,
        action: PolicyAction,
        security_level: SecurityLevel,
        tool_risk: Option<&str>,
    ) -> PolicyDecision {
        // L3 Air-gapped 特殊处理
        if security_level == SecurityLevel::Airgapped {
            match action {
                PolicyAction::View => return PolicyDecision::Allow,
                PolicyAction::SendToLocalLLM => return PolicyDecision::Allow,
                _ => return PolicyDecision::Deny,
            }
        }

        // L2 Secret 特殊处理
        if security_level == SecurityLevel::Secret {
            match action {
                PolicyAction::SendToCloudLLM => return PolicyDecision::Deny,
                PolicyAction::Export | PolicyAction::Share => return PolicyDecision::Deny,
                PolicyAction::ToolCall if tool_risk == Some("R3") => return PolicyDecision::Confirm,
                _ => {}
            }
        }

        // 检查规则
        for rule in &self.rules {
            if rule.matches(&action, &security_level) {
                return rule.decision.clone();
            }
        }

        PolicyDecision::Allow
    }
}

impl Default for PolicyEngine {
    fn default() -> Self {
        Self::new()
    }
}


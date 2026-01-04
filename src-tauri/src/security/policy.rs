//! 策略引擎
//! 
//! 基于安全等级控制数据访问和操作权限

use super::levels::SecurityLevel;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// 操作类型
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Operation {
    /// 读取
    Read,
    /// 写入
    Write,
    /// 删除
    Delete,
    /// 导出/分享
    Export,
    /// 同步到云端
    Sync,
    /// 发送给云端 LLM
    CloudLlm,
    /// 发送给本地 LLM
    LocalLlm,
    /// Agent 自动执行
    Agent,
    /// 搜索
    Search,
}

/// 策略检查结果
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PolicyResult {
    /// 是否允许
    pub allowed: bool,
    /// 是否需要用户确认
    pub requires_confirmation: bool,
    /// 原因说明
    pub reason: String,
    /// 建议的替代方案
    pub alternatives: Vec<String>,
}

impl PolicyResult {
    pub fn allow(reason: impl Into<String>) -> Self {
        Self {
            allowed: true,
            requires_confirmation: false,
            reason: reason.into(),
            alternatives: vec![],
        }
    }

    pub fn allow_with_confirmation(reason: impl Into<String>) -> Self {
        Self {
            allowed: true,
            requires_confirmation: true,
            reason: reason.into(),
            alternatives: vec![],
        }
    }

    pub fn deny(reason: impl Into<String>) -> Self {
        Self {
            allowed: false,
            requires_confirmation: false,
            reason: reason.into(),
            alternatives: vec![],
        }
    }

    pub fn deny_with_alternatives(reason: impl Into<String>, alternatives: Vec<String>) -> Self {
        Self {
            allowed: false,
            requires_confirmation: false,
            reason: reason.into(),
            alternatives,
        }
    }
}

/// 策略引擎
pub struct PolicyEngine {
    /// 自定义规则覆盖
    overrides: HashMap<(SecurityLevel, Operation), bool>,
}

impl PolicyEngine {
    /// 创建策略引擎
    pub fn new() -> Self {
        Self {
            overrides: HashMap::new(),
        }
    }

    /// 检查操作是否允许
    pub fn check(&self, level: SecurityLevel, operation: Operation) -> PolicyResult {
        // 检查是否有自定义覆盖
        if let Some(&allowed) = self.overrides.get(&(level, operation)) {
            return if allowed {
                PolicyResult::allow("用户自定义策略允许")
            } else {
                PolicyResult::deny("用户自定义策略禁止")
            };
        }

        // 默认策略
        self.default_policy(level, operation)
    }

    /// 默认策略规则
    fn default_policy(&self, level: SecurityLevel, operation: Operation) -> PolicyResult {
        match operation {
            Operation::Read | Operation::Write | Operation::Search => {
                // 读写搜索始终允许
                PolicyResult::allow("基本操作始终允许")
            }

            Operation::Delete => {
                // 删除需要确认
                match level {
                    SecurityLevel::Airgapped => PolicyResult::allow_with_confirmation(
                        "绝密级数据删除需要二次确认"
                    ),
                    _ => PolicyResult::allow("允许删除")
                }
            }

            Operation::Export => {
                match level {
                    SecurityLevel::Public => PolicyResult::allow("公开数据可以导出"),
                    SecurityLevel::Personal => PolicyResult::allow_with_confirmation(
                        "个人数据导出需要确认"
                    ),
                    SecurityLevel::Secret | SecurityLevel::Airgapped => PolicyResult::deny_with_alternatives(
                        "机密/绝密数据不允许导出",
                        vec!["降低安全等级后再导出".to_string()],
                    ),
                }
            }

            Operation::Sync => {
                match level {
                    SecurityLevel::Public | SecurityLevel::Personal => {
                        PolicyResult::allow("允许同步到云端")
                    }
                    SecurityLevel::Secret => PolicyResult::allow_with_confirmation(
                        "机密数据同步需要端到端加密"
                    ),
                    SecurityLevel::Airgapped => PolicyResult::deny(
                        "绝密数据禁止同步到云端"
                    ),
                }
            }

            Operation::CloudLlm => {
                match level {
                    SecurityLevel::Public => PolicyResult::allow("公开数据可以发送给云端 LLM"),
                    SecurityLevel::Personal => PolicyResult::allow_with_confirmation(
                        "个人数据发送给云端 LLM 需要确认，建议脱敏处理"
                    ),
                    SecurityLevel::Secret | SecurityLevel::Airgapped => PolicyResult::deny_with_alternatives(
                        "机密/绝密数据禁止发送给云端 LLM",
                        vec![
                            "使用本地 LLM 处理".to_string(),
                            "对内容进行脱敏处理".to_string(),
                        ],
                    ),
                }
            }

            Operation::LocalLlm => {
                // 本地 LLM 始终允许
                PolicyResult::allow("本地 LLM 处理始终允许")
            }

            Operation::Agent => {
                match level {
                    SecurityLevel::Public | SecurityLevel::Personal => {
                        PolicyResult::allow("允许 Agent 自动执行")
                    }
                    SecurityLevel::Secret => PolicyResult::allow_with_confirmation(
                        "机密数据的 Agent 操作需要确认"
                    ),
                    SecurityLevel::Airgapped => PolicyResult::deny(
                        "绝密数据禁止 Agent 自动执行"
                    ),
                }
            }
        }
    }

    /// 添加自定义规则
    pub fn add_override(&mut self, level: SecurityLevel, operation: Operation, allowed: bool) {
        self.overrides.insert((level, operation), allowed);
    }

    /// 移除自定义规则
    pub fn remove_override(&mut self, level: SecurityLevel, operation: Operation) {
        self.overrides.remove(&(level, operation));
    }

    /// 批量检查多个操作
    pub fn check_batch(&self, level: SecurityLevel, operations: &[Operation]) -> HashMap<Operation, PolicyResult> {
        operations.iter()
            .map(|op| (*op, self.check(level, *op)))
            .collect()
    }

    /// 获取某等级允许的所有操作
    pub fn get_allowed_operations(&self, level: SecurityLevel) -> Vec<Operation> {
        let all_ops = [
            Operation::Read,
            Operation::Write,
            Operation::Delete,
            Operation::Export,
            Operation::Sync,
            Operation::CloudLlm,
            Operation::LocalLlm,
            Operation::Agent,
            Operation::Search,
        ];

        all_ops.into_iter()
            .filter(|op| self.check(level, *op).allowed)
            .collect()
    }

    /// 获取某等级需要确认的操作
    pub fn get_confirmation_required(&self, level: SecurityLevel) -> Vec<Operation> {
        let all_ops = [
            Operation::Read,
            Operation::Write,
            Operation::Delete,
            Operation::Export,
            Operation::Sync,
            Operation::CloudLlm,
            Operation::LocalLlm,
            Operation::Agent,
            Operation::Search,
        ];

        all_ops.into_iter()
            .filter(|op| self.check(level, *op).requires_confirmation)
            .collect()
    }
}

impl Default for PolicyEngine {
    fn default() -> Self {
        Self::new()
    }
}

/// 全局策略引擎实例
static POLICY_ENGINE: std::sync::OnceLock<PolicyEngine> = std::sync::OnceLock::new();

/// 获取全局策略引擎
pub fn policy() -> &'static PolicyEngine {
    POLICY_ENGINE.get_or_init(PolicyEngine::new)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_public_data_policies() {
        let engine = PolicyEngine::new();
        
        assert!(engine.check(SecurityLevel::Public, Operation::Export).allowed);
        assert!(engine.check(SecurityLevel::Public, Operation::CloudLlm).allowed);
        assert!(engine.check(SecurityLevel::Public, Operation::Sync).allowed);
    }

    #[test]
    fn test_airgapped_data_policies() {
        let engine = PolicyEngine::new();
        
        assert!(!engine.check(SecurityLevel::Airgapped, Operation::Export).allowed);
        assert!(!engine.check(SecurityLevel::Airgapped, Operation::CloudLlm).allowed);
        assert!(!engine.check(SecurityLevel::Airgapped, Operation::Sync).allowed);
        assert!(engine.check(SecurityLevel::Airgapped, Operation::LocalLlm).allowed);
    }

    #[test]
    fn test_override() {
        let mut engine = PolicyEngine::new();
        
        // 默认绝密数据不能同步
        assert!(!engine.check(SecurityLevel::Airgapped, Operation::Sync).allowed);
        
        // 添加覆盖规则
        engine.add_override(SecurityLevel::Airgapped, Operation::Sync, true);
        assert!(engine.check(SecurityLevel::Airgapped, Operation::Sync).allowed);
        
        // 移除覆盖规则
        engine.remove_override(SecurityLevel::Airgapped, Operation::Sync);
        assert!(!engine.check(SecurityLevel::Airgapped, Operation::Sync).allowed);
    }
}


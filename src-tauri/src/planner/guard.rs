//! SideEffectGuard - 副作用门控
//!
//! 系统级强约束，在进入执行器前决定 READ/WRITE/CLARIFY
//!
//! 门控规则：
//! 1. 用户语句有明显查询信号 → 禁止直接写
//! 2. 写操作缺关键定位信息 → 进入澄清
//! 3. 高风险动作 → 必须二次确认

use super::types::*;

/// 副作用门控配置
#[derive(Debug, Clone)]
pub struct GuardConfig {
    /// 查询信号关键词
    pub query_signals: Vec<String>,
    /// 动作信号关键词
    pub action_signals: Vec<String>,
    /// 是否启用高风险确认
    pub require_high_risk_confirmation: bool,
}

impl Default for GuardConfig {
    fn default() -> Self {
        Self {
            query_signals: vec![
                "有什么".to_string(),
                "有哪些".to_string(),
                "有多少".to_string(),
                "有几个".to_string(),
                "查看".to_string(),
                "列出".to_string(),
                "显示".to_string(),
                "看看".to_string(),
                "找找".to_string(),
                "什么".to_string(),
                "哪些".to_string(),
                "哪个".to_string(),
                "搜索".to_string(),
                "查询".to_string(),
            ],
            action_signals: vec![
                "创建".to_string(),
                "新建".to_string(),
                "添加".to_string(),
                "记录".to_string(),
                "保存".to_string(),
                "删除".to_string(),
                "移除".to_string(),
                "完成".to_string(),
                "标记".to_string(),
                "修改".to_string(),
                "更新".to_string(),
                "编辑".to_string(),
            ],
            require_high_risk_confirmation: true,
        }
    }
}

/// 副作用门控
pub struct SideEffectGuard {
    config: GuardConfig,
}

impl SideEffectGuard {
    pub fn new() -> Self {
        Self {
            config: GuardConfig::default(),
        }
    }

    pub fn with_config(config: GuardConfig) -> Self {
        Self { config }
    }

    /// 门控检查 - 核心方法
    ///
    /// 输入：Plan + 原始用户输入
    /// 输出：三态决策 (EXECUTE_READ / EXECUTE_WRITE / CLARIFY)
    pub fn check(&self, plan: &Plan, input: &str, confirmation_token: Option<&str>) -> GuardDecision {
        let input_lower = input.to_lowercase();
        let has_query_signal = self.has_query_signal(&input_lower);
        let has_action_signal = self.has_action_signal(&input_lower);

        // 1. READ 意图 → 直接允许
        if plan.intent_kind == IntentKind::Read {
            return GuardDecision::ExecuteRead {
                plan: plan.clone(),
            };
        }

        // 2. WRITE 意图但有查询信号且无动作信号 → 澄清
        if plan.intent_kind == IntentKind::Write && has_query_signal && !has_action_signal {
            return self.clarify_read_or_write(plan, input);
        }

        // 3. WRITE 意图缺少关键信息 → 澄清
        if let Some(clarification) = self.check_missing_info(plan) {
            return clarification;
        }

        // 4. 高风险写操作 → 检查确认
        if self.is_high_risk(plan) {
            // 如果已有确认令牌，验证它
            if let Some(token) = confirmation_token {
                if self.verify_confirmation_token(token, plan) {
                    return GuardDecision::ExecuteWrite {
                        plan: plan.clone(),
                        confirmation_token: Some(token.to_string()),
                    };
                }
            }

            // 需要确认
            if plan.requires_confirmation || self.config.require_high_risk_confirmation {
                return self.require_confirmation(plan, input);
            }
        }

        // 5. 普通写操作 → 允许
        GuardDecision::ExecuteWrite {
            plan: plan.clone(),
            confirmation_token: None,
        }
    }

    /// 检查是否有查询信号
    fn has_query_signal(&self, input: &str) -> bool {
        self.config.query_signals.iter().any(|s| input.contains(s))
    }

    /// 检查是否有动作信号
    fn has_action_signal(&self, input: &str) -> bool {
        self.config.action_signals.iter().any(|s| input.contains(s))
    }

    /// 检查是否高风险
    fn is_high_risk(&self, plan: &Plan) -> bool {
        plan.operation()
            .map(|op| op.is_high_risk())
            .unwrap_or(false)
    }

    /// 检查缺失信息
    fn check_missing_info(&self, plan: &Plan) -> Option<GuardDecision> {
        // 需要 resource_id 但没有
        if plan.requires_resource_id() && plan.target.resource_id.is_none() {
            let resource_name = match plan.target.resource_type {
                ResourceType::Task => "任务",
                ResourceType::Entry => "记录",
                ResourceType::CalendarEvent => "日程",
                ResourceType::Setting => "设置",
            };

            let operation_name = match plan.write_operation {
                Some(WriteOperation::Update) => "更新",
                Some(WriteOperation::Delete) => "删除",
                Some(WriteOperation::Complete) => "完成",
                _ => "操作",
            };

            return Some(GuardDecision::Clarify {
                question: format!("请指定要{}的{}是哪一个？", operation_name, resource_name),
                options: vec![
                    ClarifyOption {
                        label: "查看列表选择".to_string(),
                        value: "list".to_string(),
                        example: Some(format!("查看我的{}", resource_name)),
                    },
                    ClarifyOption {
                        label: "输入名称或 ID".to_string(),
                        value: "specify".to_string(),
                        example: Some(format!("{}名称为「xxx」的{}", operation_name, resource_name)),
                    },
                ],
                original_input: String::new(),
                partial_plan: Some(plan.clone()),
            });
        }

        // 创建操作但缺少必要参数
        if let Some(WriteOperation::Create) = plan.write_operation {
            let required_field = match plan.target.resource_type {
                ResourceType::Task => "title",
                _ => "content",
            };

            if !plan.args.contains_key(required_field) {
                let field_name = match required_field {
                    "title" => "标题",
                    _ => "内容",
                };

                return Some(GuardDecision::Clarify {
                    question: format!("请提供{}的{}", 
                        match plan.target.resource_type {
                            ResourceType::Task => "任务",
                            ResourceType::Entry => "记录",
                            ResourceType::CalendarEvent => "日程",
                            ResourceType::Setting => "设置",
                        },
                        field_name
                    ),
                    options: vec![],
                    original_input: String::new(),
                    partial_plan: Some(plan.clone()),
                });
            }
        }

        None
    }

    /// 澄清：查询还是写入
    fn clarify_read_or_write(&self, plan: &Plan, input: &str) -> GuardDecision {
        let resource_name = match plan.target.resource_type {
            ResourceType::Task => "任务",
            ResourceType::Entry => "记录",
            ResourceType::CalendarEvent => "日程",
            ResourceType::Setting => "设置",
        };

        GuardDecision::Clarify {
            question: format!("您是想查看{}还是创建新的{}？", resource_name, resource_name),
            options: vec![
                ClarifyOption {
                    label: format!("查看我的{}", resource_name),
                    value: "read".to_string(),
                    example: Some(format!("列出所有{}", resource_name)),
                },
                ClarifyOption {
                    label: format!("创建新{}", resource_name),
                    value: "write".to_string(),
                    example: Some(format!("创建{}：xxx", resource_name)),
                },
            ],
            original_input: input.to_string(),
            partial_plan: Some(plan.clone()),
        }
    }

    /// 需要确认
    fn require_confirmation(&self, plan: &Plan, input: &str) -> GuardDecision {
        let resource_name = match plan.target.resource_type {
            ResourceType::Task => "任务",
            ResourceType::Entry => "记录",
            ResourceType::CalendarEvent => "日程",
            ResourceType::Setting => "设置",
        };

        let operation_name = match plan.write_operation {
            Some(WriteOperation::Delete) => "删除",
            Some(WriteOperation::Update) => "更新",
            _ => "操作",
        };

        let resource_id = plan.target.resource_id.as_deref().unwrap_or("未指定");

        // 生成确认令牌
        let token = generate_confirmation_token(plan);

        GuardDecision::Clarify {
            question: format!(
                "⚠️ 即将{}{}「{}」，此操作{}，确认执行吗？",
                operation_name,
                resource_name,
                resource_id,
                if matches!(plan.write_operation, Some(WriteOperation::Delete)) {
                    "不可逆"
                } else {
                    "将产生变更"
                }
            ),
            options: vec![
                ClarifyOption {
                    label: "确认执行".to_string(),
                    value: format!("confirm:{}", token),
                    example: None,
                },
                ClarifyOption {
                    label: "取消".to_string(),
                    value: "cancel".to_string(),
                    example: None,
                },
            ],
            original_input: input.to_string(),
            partial_plan: Some(plan.clone()),
        }
    }

    /// 验证确认令牌
    fn verify_confirmation_token(&self, token: &str, plan: &Plan) -> bool {
        // 简单验证：检查令牌是否匹配
        let expected = generate_confirmation_token(plan);
        token == expected
    }
}

impl Default for SideEffectGuard {
    fn default() -> Self {
        Self::new()
    }
}

/// 生成确认令牌
fn generate_confirmation_token(plan: &Plan) -> String {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};

    let mut hasher = DefaultHasher::new();
    plan.intent_kind.to_string().hash(&mut hasher);
    if let Some(op) = &plan.write_operation {
        format!("{:?}", op).hash(&mut hasher);
    }
    plan.target.resource_type.to_string().hash(&mut hasher);
    if let Some(id) = &plan.target.resource_id {
        id.hash(&mut hasher);
    }

    format!("{:x}", hasher.finish())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn make_read_plan() -> Plan {
        Plan {
            intent_kind: IntentKind::Read,
            read_operation: Some(ReadOperation::List),
            write_operation: None,
            target: Target {
                resource_type: ResourceType::Task,
                resource_id: None,
                filters: None,
            },
            args: HashMap::new(),
            requires_confirmation: false,
            reasoning: None,
            confidence: 0.9,
        }
    }

    fn make_write_plan() -> Plan {
        Plan {
            intent_kind: IntentKind::Write,
            read_operation: None,
            write_operation: Some(WriteOperation::Create),
            target: Target {
                resource_type: ResourceType::Task,
                resource_id: None,
                filters: None,
            },
            args: {
                let mut args = HashMap::new();
                args.insert("title".to_string(), serde_json::Value::String("测试任务".to_string()));
                args
            },
            requires_confirmation: false,
            reasoning: None,
            confidence: 0.9,
        }
    }

    #[test]
    fn test_guard_allows_read() {
        let guard = SideEffectGuard::new();
        let plan = make_read_plan();

        let decision = guard.check(&plan, "查看我的任务", None);
        assert!(matches!(decision, GuardDecision::ExecuteRead { .. }));
    }

    #[test]
    fn test_guard_allows_write_with_action_signal() {
        let guard = SideEffectGuard::new();
        let plan = make_write_plan();

        let decision = guard.check(&plan, "创建任务：完成报告", None);
        assert!(matches!(decision, GuardDecision::ExecuteWrite { .. }));
    }

    #[test]
    fn test_guard_clarifies_ambiguous() {
        let guard = SideEffectGuard::new();
        let plan = Plan {
            intent_kind: IntentKind::Write,
            read_operation: None,
            write_operation: Some(WriteOperation::Create),
            target: Target {
                resource_type: ResourceType::Task,
                resource_id: None,
                filters: None,
            },
            args: HashMap::new(),
            requires_confirmation: false,
            reasoning: None,
            confidence: 0.5,
        };

        // 有查询信号但无动作信号
        let decision = guard.check(&plan, "任务有哪些", None);
        assert!(matches!(decision, GuardDecision::Clarify { .. }));
    }

    #[test]
    fn test_guard_requires_resource_id_for_update() {
        let guard = SideEffectGuard::new();
        let plan = Plan {
            intent_kind: IntentKind::Write,
            read_operation: None,
            write_operation: Some(WriteOperation::Update),
            target: Target {
                resource_type: ResourceType::Task,
                resource_id: None, // 缺少 ID
                filters: None,
            },
            args: HashMap::new(),
            requires_confirmation: false,
            reasoning: None,
            confidence: 0.9,
        };

        let decision = guard.check(&plan, "更新任务", None);
        assert!(matches!(decision, GuardDecision::Clarify { .. }));
    }
}

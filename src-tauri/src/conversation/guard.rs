//! Guard 条件 - 状态转换的核心护栏
//!
//! 定义了状态机转换的 Guard 条件，是"连贯性"的关键实现

use super::types::*;
use regex::Regex;

/// 澄清 Guard 条件
pub struct DisambiguateGuard;

impl DisambiguateGuard {
    /// 判断是否需要澄清
    ///
    /// 触发澄清的条件（任一满足）：
    /// 1. 置信度低于阈值
    /// 2. 多意图冲突（Top-2 置信度接近）
    /// 3. 会写入 Workspace 但关键槽缺失
    /// 4. 输入是陈述句且可能被误当指令
    pub fn needs_clarification(intent: &IntentV2, _context: &SessionContext) -> bool {
        // 规则 1: 置信度低于阈值
        if intent.confidence < Self::confidence_threshold(&intent.domain) {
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

    /// 判断是否可以直接执行（跳过澄清）
    ///
    /// 允许直接执行的条件：
    /// 1. 高置信度 + 只读操作
    /// 2. 写操作但槽齐全 + 用户显式命令格式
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

    /// 按域调整置信度阈值
    fn confidence_threshold(domain: &IntentDomain) -> f32 {
        match domain {
            IntentDomain::Task => 0.80,     // 任务操作要求更高
            IntentDomain::Calendar => 0.80, // 日历操作要求更高
            IntentDomain::Note | IntentDomain::Entry => 0.70,
            IntentDomain::Search => 0.65, // 只读操作可以宽松
            IntentDomain::Chat => 0.50,
            IntentDomain::Device | IntentDomain::System => 0.75,
            IntentDomain::Unknown => 0.90, // 未知域要求最高
        }
    }

    /// 检测陈述句歧义（如"一会跑步"、"今天有点累"）
    fn is_statement_ambiguous(input: &str, domain: &IntentDomain) -> bool {
        // 陈述句模式
        let statement_patterns = [
            "一会", "等会", "待会", "马上", // 时间模糊
            "有点", "感觉", "好像", "可能", // 情绪/不确定
            "想", "要",   // 意愿但非命令
        ];

        let is_statement = statement_patterns.iter().any(|p| input.contains(p));

        // 陈述句 + 非明确 Chat 域 = 需要澄清
        is_statement && !matches!(domain, IntentDomain::Chat)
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

        command_patterns
            .iter()
            .any(|p| Regex::new(p).map(|r| r.is_match(input)).unwrap_or(false))
    }
}

/// 确认策略
pub struct ConfirmationPolicy;

impl ConfirmationPolicy {
    /// 评估操作风险等级
    pub fn assess_risk(intent: &IntentV2, _context: &SessionContext) -> RiskLevel {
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
                        // 日历事件默认 R2
                        // TODO: 检查日程冲突，有冲突则 R3
                        RiskLevel::R2
                    }
                    _ => RiskLevel::R1,
                }
            }

            // 更新/完成/延期操作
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
        summary: &str,
    ) -> ConfirmationMessage {
        match risk {
            RiskLevel::R0 => ConfirmationMessage::none(),

            RiskLevel::R1 => ConfirmationMessage::simple(
                format!("要{}吗？", summary),
                vec!["是".to_string(), "否".to_string()],
            ),

            RiskLevel::R2 => {
                let changes = Self::extract_changes(intent);
                ConfirmationMessage::detailed(
                    format!("即将{}：", Self::action_description(&intent.action)),
                    changes,
                    vec![
                        "确认".to_string(),
                        "修改".to_string(),
                        "取消".to_string(),
                    ],
                )
            }

            RiskLevel::R3 => {
                let changes = Self::extract_changes(intent);
                let warnings = vec!["此操作不可逆".to_string()];
                ConfirmationMessage::critical(
                    format!(
                        "⚠️ 高风险操作：{}",
                        Self::action_description(&intent.action)
                    ),
                    changes,
                    warnings,
                    vec!["确认执行".to_string(), "取消".to_string()],
                )
            }
        }
    }

    /// 提取变更摘要
    fn extract_changes(intent: &IntentV2) -> Vec<String> {
        let mut changes = Vec::new();

        // 从槽位提取变更
        for (key, slot) in &intent.slots {
            let value_str = match &slot.value {
                serde_json::Value::String(s) => s.clone(),
                v => v.to_string(),
            };
            changes.push(format!("{}: {}", key, value_str));
        }

        if changes.is_empty() {
            changes.push(intent.original_input.clone());
        }

        changes
    }

    /// 动作描述
    fn action_description(action: &IntentAction) -> &'static str {
        match action {
            IntentAction::Create => "创建",
            IntentAction::Update => "更新",
            IntentAction::Delete => "删除",
            IntentAction::Complete => "完成",
            IntentAction::List => "列出",
            IntentAction::Query => "查询",
            IntentAction::Snooze => "延期",
            IntentAction::None => "执行",
        }
    }
}

/// 取消命令检测
pub struct CancelGuard;

impl CancelGuard {
    /// 检测是否是取消命令
    pub fn is_cancel_command(input: &str) -> bool {
        let cancel_patterns = [
            "算了", "取消", "不要了", "不用了", "别了", "停", "stop", "cancel", "abort", "quit",
        ];
        let input_lower = input.to_lowercase();
        cancel_patterns
            .iter()
            .any(|p| input_lower.contains(*p))
    }

    /// 检测是否是确认命令
    pub fn is_confirm_command(input: &str) -> bool {
        let confirm_patterns = [
            "是",
            "好",
            "确定",
            "确认",
            "可以",
            "行",
            "yes",
            "ok",
            "confirm",
            "y",
        ];
        let input_lower = input.to_lowercase().trim().to_string();
        confirm_patterns.iter().any(|p| input_lower == *p)
    }

    /// 检测是否是修改命令
    pub fn is_modify_command(input: &str) -> bool {
        let modify_patterns = [
            "修改", "改成", "改为", "换成", "调整", "改一下", "modify", "change",
        ];
        let input_lower = input.to_lowercase();
        modify_patterns.iter().any(|p| input_lower.contains(*p))
    }

    /// 检测是否是回退命令
    pub fn is_back_command(input: &str) -> bool {
        let back_patterns = ["返回", "上一步", "回退", "back", "undo"];
        let input_lower = input.to_lowercase();
        back_patterns.iter().any(|p| input_lower.contains(*p))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_explicit_command() {
        assert!(DisambiguateGuard::is_explicit_command("创建任务 跑步"));
        assert!(DisambiguateGuard::is_explicit_command("添加日程 开会"));
        assert!(DisambiguateGuard::is_explicit_command("搜索 会议记录"));
        assert!(!DisambiguateGuard::is_explicit_command("一会跑步"));
        assert!(!DisambiguateGuard::is_explicit_command("今天有点累"));
    }

    #[test]
    fn test_is_statement_ambiguous() {
        assert!(DisambiguateGuard::is_statement_ambiguous(
            "一会跑步",
            &IntentDomain::Task
        ));
        assert!(DisambiguateGuard::is_statement_ambiguous(
            "有点累",
            &IntentDomain::Note
        ));
        assert!(!DisambiguateGuard::is_statement_ambiguous(
            "一会跑步",
            &IntentDomain::Chat
        ));
        assert!(!DisambiguateGuard::is_statement_ambiguous(
            "创建任务 跑步",
            &IntentDomain::Task
        ));
    }

    #[test]
    fn test_cancel_detection() {
        assert!(CancelGuard::is_cancel_command("算了"));
        assert!(CancelGuard::is_cancel_command("取消"));
        assert!(CancelGuard::is_cancel_command("不要了"));
        assert!(CancelGuard::is_cancel_command("cancel"));
        assert!(!CancelGuard::is_cancel_command("确定"));
    }

    #[test]
    fn test_confirm_detection() {
        assert!(CancelGuard::is_confirm_command("是"));
        assert!(CancelGuard::is_confirm_command("好"));
        assert!(CancelGuard::is_confirm_command("确定"));
        assert!(CancelGuard::is_confirm_command("yes"));
        assert!(!CancelGuard::is_confirm_command("不要"));
    }

    #[test]
    fn test_risk_assessment() {
        let context = SessionContext {
            session_id: "test".to_string(),
            mode: SessionMode::Chat,
            fsm_state: ConversationState::Idle,
            has_active_flow: false,
            list_context_type: None,
        };

        // 只读操作 = R0
        let mut intent = IntentV2::default();
        intent.action = IntentAction::List;
        assert_eq!(ConfirmationPolicy::assess_risk(&intent, &context), RiskLevel::R0);

        // 创建 Note = R1
        intent.action = IntentAction::Create;
        intent.domain = IntentDomain::Note;
        assert_eq!(ConfirmationPolicy::assess_risk(&intent, &context), RiskLevel::R1);

        // 删除 = R3
        intent.action = IntentAction::Delete;
        assert_eq!(ConfirmationPolicy::assess_risk(&intent, &context), RiskLevel::R3);
    }
}


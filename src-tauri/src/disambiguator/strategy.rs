//! 澄清策略配置
//!
//! 定义何时需要澄清、澄清的优先级等规则

use crate::conversation::types::*;

/// 澄清策略配置
#[derive(Debug, Clone)]
pub struct DisambiguationConfig {
    /// 置信度阈值（低于此值触发澄清）
    pub confidence_threshold: f32,
    /// 多候选阈值（Top-2 差值低于此值触发澄清）
    pub multi_intent_threshold: f32,
    /// 最大澄清轮次
    pub max_rounds: u32,
    /// 超时时间（秒）
    pub timeout_seconds: u64,
    /// 是否启用智能默认值
    pub enable_smart_defaults: bool,
}

impl Default for DisambiguationConfig {
    fn default() -> Self {
        Self {
            confidence_threshold: 0.75,
            multi_intent_threshold: 0.15,
            max_rounds: 3,
            timeout_seconds: 300, // 5 分钟
            enable_smart_defaults: true,
        }
    }
}

/// 澄清原因
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClarificationReason {
    /// 置信度低
    LowConfidence,
    /// 多意图冲突
    MultiIntent,
    /// 缺少必填槽位
    MissingSlots,
    /// 陈述句歧义
    StatementAmbiguous,
    /// 高风险操作确认
    HighRiskConfirmation,
}

impl ClarificationReason {
    /// 从字符串解析
    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "low_confidence" => Some(Self::LowConfidence),
            "multi_intent" => Some(Self::MultiIntent),
            "missing_slots" => Some(Self::MissingSlots),
            "statement_ambiguous" => Some(Self::StatementAmbiguous),
            "high_risk" => Some(Self::HighRiskConfirmation),
            _ => None,
        }
    }

    /// 获取优先级（数字越小优先级越高）
    pub fn priority(&self) -> u32 {
        match self {
            Self::HighRiskConfirmation => 1,
            Self::StatementAmbiguous => 2,
            Self::MultiIntent => 3,
            Self::MissingSlots => 4,
            Self::LowConfidence => 5,
        }
    }
}

/// 澄清类型
#[derive(Debug, Clone)]
pub enum ClarificationType {
    /// 确认意图领域（任务/记录/闲聊）
    ConfirmDomain {
        candidates: Vec<(IntentDomain, f32)>,
    },
    /// 补充缺失槽位
    FillSlot {
        slot_name: String,
        slot_description: String,
        suggestions: Vec<String>,
    },
    /// 确认高风险操作
    ConfirmRisk {
        operation: String,
        impact: String,
    },
    /// 消歧（多个可能的理解）
    Disambiguate {
        options: Vec<String>,
    },
}

/// 澄清策略判断器
pub struct DisambiguationStrategy {
    config: DisambiguationConfig,
}

impl DisambiguationStrategy {
    pub fn new() -> Self {
        Self {
            config: DisambiguationConfig::default(),
        }
    }

    pub fn with_config(config: DisambiguationConfig) -> Self {
        Self { config }
    }

    /// 判断是否需要澄清
    pub fn needs_clarification(&self, intent: &IntentV2) -> bool {
        !self.get_reasons(intent).is_empty()
    }

    /// 获取澄清原因（按优先级排序）
    pub fn get_reasons(&self, intent: &IntentV2) -> Vec<ClarificationReason> {
        let mut reasons = Vec::new();

        // 检查各种原因
        if intent.confidence < self.config.confidence_threshold {
            reasons.push(ClarificationReason::LowConfidence);
        }

        if let Some(candidates) = &intent.candidates {
            let candidates: &Vec<IntentCandidate> = candidates;
            if candidates.len() >= 2 {
                let diff = candidates[0].confidence - candidates[1].confidence;
                if diff < self.config.multi_intent_threshold {
                    reasons.push(ClarificationReason::MultiIntent);
                }
            }
        }

        if intent.missing_slots.iter().any(|s| s.is_required) {
            reasons.push(ClarificationReason::MissingSlots);
        }

        if intent.disambiguation_reasons.contains(&"statement_ambiguous".to_string()) {
            reasons.push(ClarificationReason::StatementAmbiguous);
        }

        // 按优先级排序
        reasons.sort_by_key(|r| r.priority());

        reasons
    }

    /// 确定澄清类型
    pub fn determine_clarification_type(&self, intent: &IntentV2) -> Option<ClarificationType> {
        let reasons = self.get_reasons(intent);
        
        if reasons.is_empty() {
            return None;
        }

        let primary_reason = &reasons[0];

        match primary_reason {
            ClarificationReason::StatementAmbiguous | ClarificationReason::MultiIntent => {
                // 确认领域
                let candidates: Vec<(IntentDomain, f32)> = if let Some(c) = &intent.candidates {
                    c.iter()
                        .take(3)
                        .map(|x| (x.domain, x.confidence))
                        .collect()
                } else {
                    vec![(intent.domain, intent.confidence)]
                };

                Some(ClarificationType::ConfirmDomain { candidates })
            }
            ClarificationReason::MissingSlots => {
                // 补充槽位（取第一个缺失的必填槽）
                if let Some(slot) = intent.missing_slots.iter().find(|s| s.is_required) {
                    Some(ClarificationType::FillSlot {
                        slot_name: slot.name.clone(),
                        slot_description: slot.description.clone(),
                        suggestions: self.get_slot_suggestions(&slot.name, intent),
                    })
                } else {
                    None
                }
            }
            ClarificationReason::HighRiskConfirmation => {
                let operation = format!("{:?}", intent.action);
                let impact = self.describe_impact(intent);
                Some(ClarificationType::ConfirmRisk { operation, impact })
            }
            ClarificationReason::LowConfidence => {
                // 给出可能的选项
                let options = self.generate_options(intent);
                Some(ClarificationType::Disambiguate { options })
            }
        }
    }

    /// 获取槽位建议值
    fn get_slot_suggestions(&self, slot_name: &str, intent: &IntentV2) -> Vec<String> {
        match slot_name {
            "due_time" => vec![
                "今天".to_string(),
                "明天".to_string(),
                "下周一".to_string(),
            ],
            "priority" => vec![
                "高".to_string(),
                "中".to_string(),
                "低".to_string(),
            ],
            "type" => {
                match intent.domain {
                    IntentDomain::Note => vec![
                        "笔记".to_string(),
                        "想法".to_string(),
                        "日记".to_string(),
                    ],
                    _ => vec![],
                }
            }
            _ => vec![],
        }
    }

    /// 描述操作影响
    fn describe_impact(&self, intent: &IntentV2) -> String {
        match intent.action {
            IntentAction::Delete => {
                if let Some(title) = intent.slots.get("title") {
                    format!("将删除「{}」，此操作不可逆", title.value)
                } else {
                    "将删除内容，此操作不可逆".to_string()
                }
            }
            IntentAction::Complete => {
                "将标记为完成".to_string()
            }
            _ => "将执行操作".to_string(),
        }
    }

    /// 生成选项
    fn generate_options(&self, intent: &IntentV2) -> Vec<String> {
        let mut options = Vec::new();

        match intent.domain {
            IntentDomain::Task => {
                options.push("创建任务".to_string());
            }
            IntentDomain::Note => {
                options.push("记录笔记".to_string());
            }
            IntentDomain::Calendar => {
                options.push("添加日程".to_string());
            }
            _ => {}
        }

        options.push("只是聊聊".to_string());
        options.push("取消".to_string());

        options
    }

    /// 检查是否超过最大澄清轮次
    pub fn is_over_limit(&self, current_round: u32) -> bool {
        current_round >= self.config.max_rounds
    }
}

impl Default for DisambiguationStrategy {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_intent(confidence: f32, has_missing_slots: bool) -> IntentV2 {
        let mut intent = IntentV2::default();
        intent.confidence = confidence;
        intent.domain = IntentDomain::Task;
        intent.action = IntentAction::Create;
        
        if has_missing_slots {
            intent.missing_slots.push(MissingSlot {
                name: "title".to_string(),
                is_required: true,
                description: "任务标题".to_string(),
                default_value: None,
            });
        }
        
        intent
    }

    #[test]
    fn test_needs_clarification_low_confidence() {
        let strategy = DisambiguationStrategy::new();
        let intent = make_intent(0.5, false);
        
        assert!(strategy.needs_clarification(&intent));
        let reasons = strategy.get_reasons(&intent);
        assert!(reasons.contains(&ClarificationReason::LowConfidence));
    }

    #[test]
    fn test_needs_clarification_missing_slots() {
        let strategy = DisambiguationStrategy::new();
        let intent = make_intent(0.9, true);
        
        assert!(strategy.needs_clarification(&intent));
        let reasons = strategy.get_reasons(&intent);
        assert!(reasons.contains(&ClarificationReason::MissingSlots));
    }

    #[test]
    fn test_no_clarification_needed() {
        let strategy = DisambiguationStrategy::new();
        let intent = make_intent(0.9, false);
        
        assert!(!strategy.needs_clarification(&intent));
    }

    #[test]
    fn test_clarification_type() {
        let strategy = DisambiguationStrategy::new();
        let intent = make_intent(0.9, true);
        
        let ctype = strategy.determine_clarification_type(&intent);
        assert!(matches!(ctype, Some(ClarificationType::FillSlot { .. })));
    }

    #[test]
    fn test_reason_priority() {
        assert!(ClarificationReason::HighRiskConfirmation.priority() < ClarificationReason::LowConfidence.priority());
        assert!(ClarificationReason::StatementAmbiguous.priority() < ClarificationReason::MissingSlots.priority());
    }
}


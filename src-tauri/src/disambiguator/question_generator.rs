//! 澄清问题生成器
//!
//! 生成自然语言的澄清问题

use super::strategy::ClarificationType;
use crate::conversation::types::*;

/// 问题生成器
pub struct QuestionGenerator;

impl QuestionGenerator {
    /// 生成澄清问题
    pub fn generate(
        intent: &IntentV2,
        clarification_type: &ClarificationType,
    ) -> ClarificationRequest {
        match clarification_type {
            ClarificationType::ConfirmDomain { candidates } => {
                Self::generate_domain_question(intent, candidates)
            }
            ClarificationType::FillSlot {
                slot_name,
                slot_description,
                suggestions,
            } => Self::generate_slot_question(intent, slot_name, slot_description, suggestions),
            ClarificationType::ConfirmRisk { operation, impact } => {
                Self::generate_risk_question(operation, impact)
            }
            ClarificationType::Disambiguate { options } => {
                Self::generate_disambiguate_question(intent, options)
            }
        }
    }

    /// 生成领域确认问题
    fn generate_domain_question(
        intent: &IntentV2,
        candidates: &[(IntentDomain, f32)],
    ) -> ClarificationRequest {
        let key_content = Self::extract_key_content(&intent.original_input);

        // 根据候选生成问题
        let question = if candidates.len() >= 2 {
            let first_label = Self::domain_label(&candidates[0].0);
            let second_label = Self::domain_label(&candidates[1].0);
            format!(
                "「{}」是想{}还是{}呢？",
                key_content, first_label, second_label
            )
        } else {
            format!("要把「{}」创建成任务吗？还是只想聊聊？", key_content)
        };

        // 生成选项
        let mut options = Vec::new();
        for (domain, _) in candidates.iter().take(3) {
            let label = Self::domain_label(domain);
            let value = Self::domain_value(domain);
            options.push(ClarificationOption {
                label,
                value,
                is_default: options.is_empty(), // 第一个为默认
            });
        }

        // 添加"取消"选项
        options.push(ClarificationOption {
            label: "不用了".to_string(),
            value: "cancel".to_string(),
            is_default: false,
        });

        ClarificationRequest {
            question,
            options,
            default_option: Some(Self::domain_value(&candidates[0].0)),
            timeout_action: ClarificationTimeout::UseDefault,
        }
    }

    /// 生成槽位补充问题
    fn generate_slot_question(
        intent: &IntentV2,
        slot_name: &str,
        slot_description: &str,
        suggestions: &[String],
    ) -> ClarificationRequest {
        let key_content = Self::extract_key_content(&intent.original_input);

        // 根据槽位类型生成友好问题
        let question = match slot_name {
            "title" | "content" => {
                format!("好的，要记录什么内容呢？")
            }
            "due_time" | "start_time" => {
                format!("「{}」安排在什么时候？", key_content)
            }
            "reminder" => {
                format!("需要提前多久提醒你？")
            }
            "priority" => {
                format!("这个任务的优先级是？")
            }
            _ => {
                format!("请提供{}：", slot_description)
            }
        };

        // 从建议生成选项
        let mut options: Vec<ClarificationOption> = suggestions
            .iter()
            .enumerate()
            .map(|(i, s)| ClarificationOption {
                label: s.clone(),
                value: s.clone(),
                is_default: i == 0,
            })
            .collect();

        // 添加"跳过"选项（对于非必填槽）
        options.push(ClarificationOption {
            label: "暂不设置".to_string(),
            value: "skip".to_string(),
            is_default: false,
        });

        ClarificationRequest {
            question,
            options,
            default_option: suggestions.first().cloned(),
            timeout_action: ClarificationTimeout::UseDefault,
        }
    }

    /// 生成风险确认问题
    fn generate_risk_question(operation: &str, impact: &str) -> ClarificationRequest {
        let question = format!("⚠️ 即将{}，{}。确定要继续吗？", operation, impact);

        ClarificationRequest {
            question,
            options: vec![
                ClarificationOption {
                    label: "确认执行".to_string(),
                    value: "confirm".to_string(),
                    is_default: false,
                },
                ClarificationOption {
                    label: "取消".to_string(),
                    value: "cancel".to_string(),
                    is_default: true, // 默认为取消（安全）
                },
            ],
            default_option: Some("cancel".to_string()),
            timeout_action: ClarificationTimeout::Cancel,
        }
    }

    /// 生成消歧问题
    fn generate_disambiguate_question(
        intent: &IntentV2,
        options: &[String],
    ) -> ClarificationRequest {
        let key_content = Self::extract_key_content(&intent.original_input);

        let question = format!("「{}」，你是想？", key_content);

        let clarification_options: Vec<ClarificationOption> = options
            .iter()
            .enumerate()
            .map(|(i, opt)| ClarificationOption {
                label: opt.clone(),
                value: Self::option_to_value(opt),
                is_default: i == 0,
            })
            .collect();

        ClarificationRequest {
            question,
            options: clarification_options,
            default_option: options.first().map(|o| Self::option_to_value(o)),
            timeout_action: ClarificationTimeout::Cancel,
        }
    }

    /// 提取关键内容
    fn extract_key_content(input: &str) -> String {
        // 移除常见前缀
        let prefixes = [
            "帮我", "请", "一会", "等会", "待会", "马上",
            "创建任务", "添加任务", "新建任务",
            "记录", "记一下",
        ];

        let mut content = input.to_string();
        for prefix in prefixes {
            content = content.replace(prefix, "");
        }

        let content = content.trim();
        if content.is_empty() {
            input.to_string()
        } else {
            content.to_string()
        }
    }

    /// 领域标签
    fn domain_label(domain: &IntentDomain) -> String {
        match domain {
            IntentDomain::Task => "创建任务".to_string(),
            IntentDomain::Note | IntentDomain::Entry => "记录笔记".to_string(),
            IntentDomain::Calendar => "添加日程".to_string(),
            IntentDomain::Search => "搜索".to_string(),
            IntentDomain::Chat => "聊聊".to_string(),
            IntentDomain::Device | IntentDomain::System => "系统设置".to_string(),
            IntentDomain::Unknown => "其他".to_string(),
        }
    }

    /// 领域值
    fn domain_value(domain: &IntentDomain) -> String {
        match domain {
            IntentDomain::Task => "task".to_string(),
            IntentDomain::Note => "note".to_string(),
            IntentDomain::Entry => "entry".to_string(),
            IntentDomain::Calendar => "calendar".to_string(),
            IntentDomain::Search => "search".to_string(),
            IntentDomain::Chat => "chat".to_string(),
            IntentDomain::Device => "device".to_string(),
            IntentDomain::System => "system".to_string(),
            IntentDomain::Unknown => "unknown".to_string(),
        }
    }

    /// 选项转值
    fn option_to_value(option: &str) -> String {
        match option {
            "创建任务" => "create_task".to_string(),
            "记录笔记" => "create_note".to_string(),
            "添加日程" => "create_calendar".to_string(),
            "只是聊聊" => "chat".to_string(),
            "取消" => "cancel".to_string(),
            _ => option.to_lowercase().replace(" ", "_"),
        }
    }
}

/// 问题模板
pub struct QuestionTemplates;

impl QuestionTemplates {
    /// 获取领域确认模板
    pub fn domain_confirm_templates() -> Vec<&'static str> {
        vec![
            "「{content}」是想{first}还是{second}呢？",
            "要把「{content}」{first}吗？还是只想{second}？",
            "你是想{first}「{content}」，还是{second}？",
        ]
    }

    /// 获取槽位补充模板
    pub fn slot_fill_templates() -> std::collections::HashMap<&'static str, Vec<&'static str>> {
        let mut templates = std::collections::HashMap::new();
        
        templates.insert(
            "due_time",
            vec![
                "「{content}」安排在什么时候？",
                "什么时候完成「{content}」？",
                "「{content}」的截止时间是？",
            ],
        );

        templates.insert(
            "reminder",
            vec![
                "需要提前多久提醒你？",
                "要设置提醒吗？提前多久？",
            ],
        );

        templates.insert(
            "title",
            vec![
                "好的，具体内容是什么？",
                "要记录什么内容呢？",
            ],
        );

        templates
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::disambiguator::strategy::ClarificationType;

    fn make_intent(input: &str) -> IntentV2 {
        let mut intent = IntentV2::default();
        intent.original_input = input.to_string();
        intent.domain = IntentDomain::Task;
        intent.action = IntentAction::Create;
        intent
    }

    #[test]
    fn test_extract_key_content() {
        assert_eq!(QuestionGenerator::extract_key_content("一会跑步"), "跑步");
        assert_eq!(QuestionGenerator::extract_key_content("帮我创建任务 买菜"), "买菜");
        assert_eq!(QuestionGenerator::extract_key_content("跑步"), "跑步");
    }

    #[test]
    fn test_generate_domain_question() {
        let intent = make_intent("一会跑步");
        let candidates = vec![
            (IntentDomain::Task, 0.6),
            (IntentDomain::Note, 0.3),
        ];
        let ctype = ClarificationType::ConfirmDomain { candidates };

        let request = QuestionGenerator::generate(&intent, &ctype);
        
        assert!(request.question.contains("跑步"));
        assert!(request.options.len() >= 2);
        assert!(request.options.iter().any(|o| o.value == "task"));
    }

    #[test]
    fn test_generate_slot_question() {
        let intent = make_intent("创建任务 跑步");
        let ctype = ClarificationType::FillSlot {
            slot_name: "due_time".to_string(),
            slot_description: "截止时间".to_string(),
            suggestions: vec!["今天".to_string(), "明天".to_string()],
        };

        let request = QuestionGenerator::generate(&intent, &ctype);
        
        assert!(request.question.contains("跑步"));
        assert!(request.options.iter().any(|o| o.label == "今天"));
    }

    #[test]
    fn test_generate_risk_question() {
        let intent = make_intent("删除任务");
        let ctype = ClarificationType::ConfirmRisk {
            operation: "删除".to_string(),
            impact: "此操作不可逆".to_string(),
        };

        let request = QuestionGenerator::generate(&intent, &ctype);
        
        assert!(request.question.contains("⚠️"));
        assert!(request.question.contains("删除"));
        // 默认应该是取消（安全）
        assert_eq!(request.default_option, Some("cancel".to_string()));
    }
}


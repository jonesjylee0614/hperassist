//! 槽位收集器
//!
//! 负责多轮槽位收集的逻辑

use super::types::{FlowState, FlowStatus};
use crate::conversation::types::{MissingSlot, SlotSource, SlotValue, ClarificationRequest, ClarificationOption, ClarificationTimeout};

/// 槽位收集结果
#[derive(Debug, Clone)]
pub enum SlotCollectionResult {
    /// 需要继续收集
    NeedMore {
        slot: MissingSlot,
        question: ClarificationRequest,
    },
    /// 收集完成
    Complete {
        slots: std::collections::HashMap<String, SlotValue>,
    },
    /// 收集失败（超过限制等）
    Failed {
        reason: String,
    },
}

/// 槽位收集器
pub struct SlotCollector;

impl SlotCollector {
    /// 检查并收集下一个槽位
    pub fn check_and_collect(flow: &FlowState) -> SlotCollectionResult {
        // 检查是否超过澄清限制
        if flow.is_over_clarification_limit() {
            return SlotCollectionResult::Failed {
                reason: "澄清次数过多".to_string(),
            };
        }

        // 检查是否所有必填槽位已收集
        if flow.all_required_filled() {
            return SlotCollectionResult::Complete {
                slots: flow.collected_slots.clone(),
            };
        }

        // 获取下一个待收集的槽位
        if let Some(slot) = flow.next_pending_slot() {
            let question = Self::generate_question(slot, flow);
            return SlotCollectionResult::NeedMore {
                slot: slot.clone(),
                question,
            };
        }

        // 没有待收集的槽位
        SlotCollectionResult::Complete {
            slots: flow.collected_slots.clone(),
        }
    }

    /// 生成槽位收集问题
    fn generate_question(slot: &MissingSlot, flow: &FlowState) -> ClarificationRequest {
        let context = flow
            .original_intent
            .as_ref()
            .map(|i| i.original_input.as_str())
            .unwrap_or("");

        // 根据槽位类型生成问题
        let (question, options) = match slot.name.as_str() {
            "title" | "content" => Self::generate_content_question(slot, context),
            "due_time" | "start_time" => Self::generate_time_question(slot, context),
            "reminder" => Self::generate_reminder_question(slot),
            "priority" => Self::generate_priority_question(slot),
            "type" => Self::generate_type_question(slot, flow),
            _ => Self::generate_generic_question(slot),
        };

        ClarificationRequest {
            question,
            options,
            default_option: slot.default_value.as_ref().and_then(|v: &serde_json::Value| v.as_str().map(|s: &str| s.to_string())),
            timeout_action: ClarificationTimeout::UseDefault,
        }
    }

    /// 生成内容问题
    fn generate_content_question(slot: &MissingSlot, context: &str) -> (String, Vec<ClarificationOption>) {
        let question = if context.is_empty() {
            format!("请提供{}：", slot.description)
        } else {
            format!("「{}」的具体内容是什么？", context)
        };

        (question, vec![])
    }

    /// 生成时间问题
    fn generate_time_question(slot: &MissingSlot, context: &str) -> (String, Vec<ClarificationOption>) {
        let question = if context.is_empty() {
            format!("{}是什么时候？", slot.description)
        } else {
            format!("「{}」安排在什么时候？", context)
        };

        let options = vec![
            ClarificationOption {
                label: "今天".to_string(),
                value: "today".to_string(),
                is_default: true,
            },
            ClarificationOption {
                label: "明天".to_string(),
                value: "tomorrow".to_string(),
                is_default: false,
            },
            ClarificationOption {
                label: "下周一".to_string(),
                value: "next_monday".to_string(),
                is_default: false,
            },
            ClarificationOption {
                label: "暂不设置".to_string(),
                value: "skip".to_string(),
                is_default: false,
            },
        ];

        (question, options)
    }

    /// 生成提醒问题
    fn generate_reminder_question(_slot: &MissingSlot) -> (String, Vec<ClarificationOption>) {
        let question = "需要提前多久提醒你？".to_string();

        let options = vec![
            ClarificationOption {
                label: "提前 10 分钟".to_string(),
                value: "10m".to_string(),
                is_default: true,
            },
            ClarificationOption {
                label: "提前 30 分钟".to_string(),
                value: "30m".to_string(),
                is_default: false,
            },
            ClarificationOption {
                label: "提前 1 小时".to_string(),
                value: "1h".to_string(),
                is_default: false,
            },
            ClarificationOption {
                label: "不需要提醒".to_string(),
                value: "skip".to_string(),
                is_default: false,
            },
        ];

        (question, options)
    }

    /// 生成优先级问题
    fn generate_priority_question(_slot: &MissingSlot) -> (String, Vec<ClarificationOption>) {
        let question = "这个任务的优先级是？".to_string();

        let options = vec![
            ClarificationOption {
                label: "高 - 紧急重要".to_string(),
                value: "high".to_string(),
                is_default: false,
            },
            ClarificationOption {
                label: "中 - 普通".to_string(),
                value: "medium".to_string(),
                is_default: true,
            },
            ClarificationOption {
                label: "低 - 不急".to_string(),
                value: "low".to_string(),
                is_default: false,
            },
        ];

        (question, options)
    }

    /// 生成类型问题
    fn generate_type_question(_slot: &MissingSlot, flow: &FlowState) -> (String, Vec<ClarificationOption>) {
        let question = "这是什么类型的记录？".to_string();

        let options = match flow.flow_type {
            super::types::FlowType::CreateNote => vec![
                ClarificationOption {
                    label: "笔记".to_string(),
                    value: "note".to_string(),
                    is_default: true,
                },
                ClarificationOption {
                    label: "想法/灵感".to_string(),
                    value: "idea".to_string(),
                    is_default: false,
                },
                ClarificationOption {
                    label: "日记".to_string(),
                    value: "diary".to_string(),
                    is_default: false,
                },
                ClarificationOption {
                    label: "知识".to_string(),
                    value: "knowledge".to_string(),
                    is_default: false,
                },
            ],
            _ => vec![],
        };

        (question, options)
    }

    /// 生成通用问题
    fn generate_generic_question(slot: &MissingSlot) -> (String, Vec<ClarificationOption>) {
        let question = format!("请提供{}：", slot.description);
        (question, vec![])
    }

    /// 解析用户输入为槽位值
    pub fn parse_slot_value(
        input: &str,
        slot: &MissingSlot,
        options: &[ClarificationOption],
    ) -> Option<SlotValue> {
        let input_trimmed = input.trim();

        // 检查是否跳过
        if input_trimmed == "skip" || input_trimmed == "跳过" || input_trimmed == "暂不设置" {
            if !slot.is_required {
                return None; // 跳过非必填槽位
            }
        }

        // 检查是否匹配选项
        for opt in options {
            if input_trimmed == opt.value || input_trimmed == opt.label {
                return Some(SlotValue {
                    value: serde_json::Value::String(opt.value.clone()),
                    confidence: 1.0,
                    source: SlotSource::UserConfirmed,
                });
            }
        }

        // 作为自由文本输入
        Some(SlotValue {
            value: serde_json::Value::String(input_trimmed.to_string()),
            confidence: 0.9,
            source: SlotSource::Extracted,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn make_flow_with_pending_slots() -> FlowState {
        let mut flow = FlowState::new("session_1", "trace_1", super::super::types::FlowType::CreateTask);
        flow.pending_slots = vec![
            MissingSlot {
                name: "title".to_string(),
                is_required: true,
                description: "任务标题".to_string(),
                default_value: None,
            },
            MissingSlot {
                name: "due_time".to_string(),
                is_required: false,
                description: "截止时间".to_string(),
                default_value: None,
            },
        ];
        flow
    }

    #[test]
    fn test_check_need_more() {
        let flow = make_flow_with_pending_slots();

        let result = SlotCollector::check_and_collect(&flow);
        assert!(matches!(result, SlotCollectionResult::NeedMore { .. }));

        if let SlotCollectionResult::NeedMore { slot, .. } = result {
            assert_eq!(slot.name, "title");
        }
    }

    #[test]
    fn test_check_complete() {
        let mut flow = make_flow_with_pending_slots();
        
        // 填充必填槽位
        flow.add_slot("title", SlotValue {
            value: serde_json::Value::String("测试".to_string()),
            confidence: 0.9,
            source: SlotSource::Extracted,
        });

        let result = SlotCollector::check_and_collect(&flow);
        
        // 还有 due_time 待收集（但非必填）
        // 如果 all_required_filled() 只检查必填，应该返回 Complete
        if flow.pending_slots.iter().all(|s| !s.is_required) {
            assert!(matches!(result, SlotCollectionResult::Complete { .. }));
        }
    }

    #[test]
    fn test_generate_time_question() {
        let slot = MissingSlot {
            name: "due_time".to_string(),
            is_required: false,
            description: "截止时间".to_string(),
            default_value: None,
        };

        let (question, options) = SlotCollector::generate_time_question(&slot, "跑步");
        
        assert!(question.contains("跑步"));
        assert!(!options.is_empty());
        assert!(options.iter().any(|o| o.value == "today"));
    }

    #[test]
    fn test_parse_slot_value() {
        let slot = MissingSlot {
            name: "priority".to_string(),
            is_required: false,
            description: "优先级".to_string(),
            default_value: None,
        };

        let options = vec![
            ClarificationOption {
                label: "高".to_string(),
                value: "high".to_string(),
                is_default: false,
            },
        ];

        // 匹配选项
        let result = SlotCollector::parse_slot_value("高", &slot, &options);
        assert!(result.is_some());
        assert_eq!(result.unwrap().value.as_str().unwrap(), "high");

        // 自由输入
        let result = SlotCollector::parse_slot_value("紧急", &slot, &options);
        assert!(result.is_some());
        assert_eq!(result.unwrap().value.as_str().unwrap(), "紧急");
    }
}


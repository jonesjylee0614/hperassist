//! 澄清回复解析器
//!
//! 解析用户对澄清问题的回复

use crate::conversation::types::*;

/// 解析结果
#[derive(Debug, Clone)]
pub enum ParsedResponse {
    /// 选择了选项
    Selection {
        value: String,
        label: String,
    },
    /// 填充了槽位
    SlotFill {
        slot_name: String,
        value: serde_json::Value,
    },
    /// 确认
    Confirm,
    /// 取消
    Cancel,
    /// 修改请求
    Modify {
        target: Option<String>,
        new_value: Option<String>,
    },
    /// 无法解析（需要重新澄清）
    Unknown {
        raw: String,
    },
}

/// 简化的解析结果（用于 API 调用）
#[derive(Debug, Clone)]
pub struct SimpleParsedResponse {
    /// 提取的槽位
    pub extracted_slots: std::collections::HashMap<String, String>,
    /// 置信度
    pub confidence: f32,
    /// 是否是确认
    pub is_confirm: bool,
    /// 是否是取消
    pub is_cancel: bool,
}

/// 回复解析器
pub struct ResponseParser;

impl ResponseParser {
    /// 简化解析（用于 API 调用）
    pub fn parse(input: &str, selected_option: Option<usize>) -> SimpleParsedResponse {
        let input_lower = input.trim().to_lowercase();
        
        // 检查确认/取消
        if Self::is_confirm(&input_lower) {
            return SimpleParsedResponse {
                extracted_slots: std::collections::HashMap::new(),
                confidence: 1.0,
                is_confirm: true,
                is_cancel: false,
            };
        }
        
        if Self::is_cancel(&input_lower) {
            return SimpleParsedResponse {
                extracted_slots: std::collections::HashMap::new(),
                confidence: 1.0,
                is_confirm: false,
                is_cancel: true,
            };
        }
        
        // 如果有选项索引，记录选择
        let mut slots = std::collections::HashMap::new();
        if let Some(idx) = selected_option {
            slots.insert("selected_option".to_string(), idx.to_string());
        }
        
        // 将输入作为内容槽位
        if !input.trim().is_empty() {
            slots.insert("content".to_string(), input.trim().to_string());
        }
        
        SimpleParsedResponse {
            extracted_slots: slots,
            confidence: 0.8,
            is_confirm: false,
            is_cancel: false,
        }
    }
    
    /// 解析用户回复（带完整上下文）
    pub fn parse_with_context(
        input: &str,
        context: &ClarificationRequest,
    ) -> ParsedResponse {
        let input_trimmed = input.trim();
        let input_lower = input_trimmed.to_lowercase();

        // 1. 首先检查确认/取消（优先级最高）
        if Self::is_confirm(&input_lower) {
            return ParsedResponse::Confirm;
        }
        if Self::is_cancel(&input_lower) {
            return ParsedResponse::Cancel;
        }

        // 2. 检查是否直接选择了选项
        if let Some(selection) = Self::match_option(input_trimmed, &context.options) {
            return selection;
        }

        // 3. 检查修改请求
        if let Some(modify) = Self::parse_modify(&input_lower) {
            return modify;
        }

        // 4. 检查数字选择
        if let Some(selection) = Self::parse_number_selection(input_trimmed, &context.options) {
            return selection;
        }

        // 5. 尝试作为槽位值解析
        if let Some(slot_fill) = Self::parse_as_slot_value(input_trimmed, context) {
            return slot_fill;
        }

        // 无法解析
        ParsedResponse::Unknown {
            raw: input_trimmed.to_string(),
        }
    }

    /// 匹配选项
    fn match_option(input: &str, options: &[ClarificationOption]) -> Option<ParsedResponse> {
        let input_lower = input.to_lowercase();

        for opt in options {
            // 完全匹配标签
            if input_lower == opt.label.to_lowercase() {
                return Some(ParsedResponse::Selection {
                    value: opt.value.clone(),
                    label: opt.label.clone(),
                });
            }

            // 完全匹配值
            if input_lower == opt.value.to_lowercase() {
                return Some(ParsedResponse::Selection {
                    value: opt.value.clone(),
                    label: opt.label.clone(),
                });
            }

            // 部分匹配标签
            if opt.label.to_lowercase().contains(&input_lower) && input_lower.len() >= 2 {
                return Some(ParsedResponse::Selection {
                    value: opt.value.clone(),
                    label: opt.label.clone(),
                });
            }
        }

        None
    }

    /// 检查是否是确认
    fn is_confirm(input: &str) -> bool {
        let confirm_patterns = [
            "是", "好", "确定", "确认", "可以", "行", "嗯", "对",
            "yes", "ok", "confirm", "y", "sure",
        ];
        confirm_patterns.iter().any(|p| input == *p)
    }

    /// 检查是否是取消
    fn is_cancel(input: &str) -> bool {
        let cancel_patterns = [
            "否", "不", "取消", "不要", "算了", "不用", "不了",
            "no", "cancel", "n", "abort", "quit",
        ];
        cancel_patterns.iter().any(|p| input.contains(*p))
    }

    /// 解析修改请求
    fn parse_modify(input: &str) -> Option<ParsedResponse> {
        let modify_patterns: [(&str, Option<&str>); 6] = [
            (r"改成(.+)", None),
            (r"换成(.+)", None),
            (r"修改(.+)", None),
            (r"调整(.+)", None),
            (r"改一下", None),
            (r"想改", None),
        ];

        for (pattern, _) in modify_patterns {
            if let Ok(regex) = regex::Regex::new(pattern) {
                if let Some(captures) = regex.captures(input) {
                    let new_value = captures.get(1).map(|m| m.as_str().trim().to_string());
                    return Some(ParsedResponse::Modify {
                        target: None,
                        new_value,
                    });
                }
            }
        }

        None
    }

    /// 解析数字选择
    fn parse_number_selection(
        input: &str,
        options: &[ClarificationOption],
    ) -> Option<ParsedResponse> {
        // 尝试解析阿拉伯数字
        if let Ok(num) = input.parse::<usize>() {
            if num > 0 && num <= options.len() {
                let opt = &options[num - 1];
                return Some(ParsedResponse::Selection {
                    value: opt.value.clone(),
                    label: opt.label.clone(),
                });
            }
        }

        // 尝试解析中文数字
        if let Some(num) = Self::chinese_to_number(input) {
            if num > 0 && num <= options.len() {
                let opt = &options[num - 1];
                return Some(ParsedResponse::Selection {
                    value: opt.value.clone(),
                    label: opt.label.clone(),
                });
            }
        }

        // 尝试解析序数词（第一个、第二个）
        if let Some(num) = Self::parse_ordinal(input) {
            if num > 0 && num <= options.len() {
                let opt = &options[num - 1];
                return Some(ParsedResponse::Selection {
                    value: opt.value.clone(),
                    label: opt.label.clone(),
                });
            }
        }

        None
    }

    /// 中文数字转阿拉伯数字
    fn chinese_to_number(s: &str) -> Option<usize> {
        match s.trim() {
            "一" => Some(1),
            "二" | "两" => Some(2),
            "三" => Some(3),
            "四" => Some(4),
            "五" => Some(5),
            "六" => Some(6),
            "七" => Some(7),
            "八" => Some(8),
            "九" => Some(9),
            "十" => Some(10),
            _ => None,
        }
    }

    /// 解析序数词
    fn parse_ordinal(input: &str) -> Option<usize> {
        // 第一、第二、第一个、第二个
        let patterns = [
            (r"第(\d+)", true),
            (r"第([一二三四五六七八九十]+)", false),
        ];

        for (pattern, is_arabic) in patterns {
            if let Ok(regex) = regex::Regex::new(pattern) {
                if let Some(captures) = regex.captures(input) {
                    if let Some(m) = captures.get(1) {
                        let s = m.as_str();
                        if is_arabic {
                            return s.parse().ok();
                        } else {
                            return Self::chinese_to_number(s);
                        }
                    }
                }
            }
        }

        None
    }

    /// 尝试作为槽位值解析
    fn parse_as_slot_value(
        input: &str,
        context: &ClarificationRequest,
    ) -> Option<ParsedResponse> {
        // 如果问题是关于时间的
        if context.question.contains("时候") || context.question.contains("时间") {
            // 尝试解析时间
            if Self::looks_like_time(input) {
                return Some(ParsedResponse::SlotFill {
                    slot_name: "due_time".to_string(),
                    value: serde_json::Value::String(input.to_string()),
                });
            }
        }

        // 如果问题是关于内容的
        if context.question.contains("内容") || context.question.contains("什么") {
            return Some(ParsedResponse::SlotFill {
                slot_name: "content".to_string(),
                value: serde_json::Value::String(input.to_string()),
            });
        }

        None
    }

    /// 检查是否看起来像时间
    fn looks_like_time(input: &str) -> bool {
        let time_patterns = [
            "今天", "明天", "后天", "下周", "下个月",
            "早上", "上午", "中午", "下午", "晚上",
            "点", "分", ":",
        ];
        time_patterns.iter().any(|p| input.contains(p))
            || regex::Regex::new(r"\d{1,2}[点:：]\d{0,2}").map(|r| r.is_match(input)).unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_context() -> ClarificationRequest {
        ClarificationRequest {
            question: "要创建任务吗？".to_string(),
            options: vec![
                ClarificationOption {
                    label: "创建任务".to_string(),
                    value: "task".to_string(),
                    is_default: true,
                },
                ClarificationOption {
                    label: "记录笔记".to_string(),
                    value: "note".to_string(),
                    is_default: false,
                },
                ClarificationOption {
                    label: "取消".to_string(),
                    value: "cancel".to_string(),
                    is_default: false,
                },
            ],
            default_option: Some("task".to_string()),
            timeout_action: ClarificationTimeout::UseDefault,
        }
    }

    #[test]
    fn test_match_option_exact() {
        let context = make_context();
        
        let result = ResponseParser::parse_with_context("创建任务", &context);
        assert!(matches!(result, ParsedResponse::Selection { value, .. } if value == "task"));
    }

    #[test]
    fn test_match_option_value() {
        let context = make_context();
        
        let result = ResponseParser::parse_with_context("task", &context);
        assert!(matches!(result, ParsedResponse::Selection { value, .. } if value == "task"));
    }

    #[test]
    fn test_number_selection() {
        let context = make_context();
        
        let result = ResponseParser::parse_with_context("1", &context);
        assert!(matches!(result, ParsedResponse::Selection { value, .. } if value == "task"));

        let result = ResponseParser::parse_with_context("2", &context);
        assert!(matches!(result, ParsedResponse::Selection { value, .. } if value == "note"));
    }

    #[test]
    fn test_chinese_number_selection() {
        let context = make_context();
        
        let result = ResponseParser::parse_with_context("一", &context);
        assert!(matches!(result, ParsedResponse::Selection { value, .. } if value == "task"));

        let result = ResponseParser::parse_with_context("第二个", &context);
        assert!(matches!(result, ParsedResponse::Selection { value, .. } if value == "note"));
    }

    #[test]
    fn test_confirm_cancel() {
        let context = make_context();
        
        let result = ResponseParser::parse_with_context("是", &context);
        assert!(matches!(result, ParsedResponse::Confirm));

        let result = ResponseParser::parse_with_context("取消", &context);
        assert!(matches!(result, ParsedResponse::Cancel));

        let result = ResponseParser::parse_with_context("算了", &context);
        assert!(matches!(result, ParsedResponse::Cancel));
    }

    #[test]
    fn test_modify() {
        let context = make_context();
        
        let result = ResponseParser::parse_with_context("改成明天", &context);
        assert!(matches!(result, ParsedResponse::Modify { new_value: Some(v), .. } if v == "明天"));
    }

    #[test]
    fn test_time_slot_fill() {
        let context = ClarificationRequest {
            question: "什么时候完成？".to_string(),
            options: vec![],
            default_option: None,
            timeout_action: ClarificationTimeout::Cancel,
        };
        
        let result = ResponseParser::parse_with_context("明天下午3点", &context);
        assert!(matches!(result, ParsedResponse::SlotFill { slot_name, .. } if slot_name == "due_time"));
    }
    
    #[test]
    fn test_simple_parse() {
        let result = ResponseParser::parse("是", None);
        assert!(result.is_confirm);
        
        let result = ResponseParser::parse("取消", None);
        assert!(result.is_cancel);
        
        let result = ResponseParser::parse("测试内容", Some(1));
        assert!(result.extracted_slots.contains_key("content"));
        assert!(result.extracted_slots.contains_key("selected_option"));
    }
}


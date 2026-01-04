//! 安全等级分类器
//! 
//! 自动检测内容的敏感程度并分配安全等级

use crate::error::AppResult;
use crate::llm::cloud::bailian::{BailianClient, Message, get_api_key_from_env};
use super::levels::SecurityLevel;

/// 敏感信息模式
pub struct SensitivePattern {
    pub pattern_type: &'static str,
    pub keywords: &'static [&'static str],
    pub suggested_level: SecurityLevel,
}

/// 预定义的敏感信息模式
const SENSITIVE_PATTERNS: &[SensitivePattern] = &[
    // L3 - 绝密级 (Air-gapped)
    SensitivePattern {
        pattern_type: "credentials",
        keywords: &["密码", "password", "secret", "api_key", "apikey", "token", "私钥", "private_key"],
        suggested_level: SecurityLevel::Airgapped,
    },
    SensitivePattern {
        pattern_type: "financial_sensitive",
        keywords: &["银行卡", "信用卡", "cvv", "账号密码", "支付密码", "交易密码"],
        suggested_level: SecurityLevel::Airgapped,
    },
    // L2 - 机密级 (Secret)
    SensitivePattern {
        pattern_type: "personal_id",
        keywords: &["身份证", "护照", "社保号", "驾照"],
        suggested_level: SecurityLevel::Secret,
    },
    SensitivePattern {
        pattern_type: "financial",
        keywords: &["工资", "薪资", "收入", "存款", "贷款", "债务", "投资"],
        suggested_level: SecurityLevel::Secret,
    },
    SensitivePattern {
        pattern_type: "health",
        keywords: &["病历", "诊断", "用药", "健康状况", "体检"],
        suggested_level: SecurityLevel::Secret,
    },
    SensitivePattern {
        pattern_type: "relationship",
        keywords: &["暗恋", "出轨", "离婚", "私密", "隐私"],
        suggested_level: SecurityLevel::Secret,
    },
    // L1 - 个人级 (Personal)
    SensitivePattern {
        pattern_type: "personal_info",
        keywords: &["电话", "手机号", "地址", "住址", "邮箱"],
        suggested_level: SecurityLevel::Personal,
    },
    SensitivePattern {
        pattern_type: "work",
        keywords: &["公司", "项目", "客户", "合同", "商业"],
        suggested_level: SecurityLevel::Personal,
    },
];

/// 安全分类器
pub struct SecurityClassifier;

impl SecurityClassifier {
    /// 基于规则检测敏感信息
    pub fn detect_sensitive_patterns(content: &str) -> Vec<(&'static str, SecurityLevel)> {
        let content_lower = content.to_lowercase();
        let mut detected = Vec::new();
        
        for pattern in SENSITIVE_PATTERNS {
            for keyword in pattern.keywords {
                if content_lower.contains(&keyword.to_lowercase()) {
                    detected.push((pattern.pattern_type, pattern.suggested_level));
                    break; // 每种模式只计一次
                }
            }
        }
        
        detected
    }

    /// 根据内容自动判断安全等级（规则版）
    pub fn classify(content: &str) -> SecurityLevel {
        let detected = Self::detect_sensitive_patterns(content);
        
        if detected.is_empty() {
            return SecurityLevel::Public;
        }
        
        // 返回检测到的最高级别
        detected.into_iter()
            .map(|(_, level)| level)
            .max()
            .unwrap_or(SecurityLevel::Public)
    }

    /// 检测是否包含敏感信息
    pub fn contains_sensitive(content: &str) -> bool {
        !Self::detect_sensitive_patterns(content).is_empty()
    }

    /// 使用 LLM 进行智能安全分析
    pub async fn classify_by_llm(content: &str) -> AppResult<(SecurityLevel, String)> {
        let api_key = get_api_key_from_env()
            .ok_or_else(|| crate::error::AppError::Internal("未设置 BAILIAN_API_KEY".to_string()))?;
        
        let client = BailianClient::new(&api_key);
        
        let prompt = format!(
            r#"请分析以下内容的敏感程度，返回安全等级和原因。

安全等级定义：
- L0 (public): 公开信息，可以分享
- L1 (personal): 个人信息，不宜公开但可云端处理
- L2 (secret): 机密信息，仅限本地处理
- L3 (airgapped): 绝密信息，需要最高保护

内容：
{}

请用 JSON 格式返回：
{{"level": "L0/L1/L2/L3", "reason": "判断理由"}}

分析结果："#,
            content
        );
        
        let messages = vec![
            Message {
                role: "user".to_string(),
                content: prompt,
            }
        ];
        
        let (response, _usage) = client.chat("qwen-turbo", messages, 0.1, Some(200)).await?;
        
        // 解析响应
        #[derive(serde::Deserialize)]
        struct LLMResponse {
            level: String,
            reason: String,
        }
        
        match serde_json::from_str::<LLMResponse>(&response.trim()) {
            Ok(result) => {
                let level = match result.level.to_uppercase().as_str() {
                    "L0" | "PUBLIC" => SecurityLevel::Public,
                    "L1" | "PERSONAL" => SecurityLevel::Personal,
                    "L2" | "SECRET" => SecurityLevel::Secret,
                    "L3" | "AIRGAPPED" => SecurityLevel::Airgapped,
                    _ => SecurityLevel::Personal, // 默认个人级
                };
                Ok((level, result.reason))
            }
            Err(_) => {
                // 解析失败，使用规则分类
                let level = Self::classify(content);
                Ok((level, "基于规则检测".to_string()))
            }
        }
    }

    /// 混合分类：优先规则，需要时 LLM 补充
    pub async fn classify_smart(content: &str) -> SecurityLevel {
        // 先用规则检测
        let rule_level = Self::classify(content);
        
        // 如果规则检测到高级别，直接返回
        if rule_level >= SecurityLevel::Secret {
            return rule_level;
        }
        
        // 如果内容较长且规则检测为低级别，用 LLM 验证
        if content.len() > 100 && rule_level <= SecurityLevel::Personal {
            if let Ok((llm_level, _)) = Self::classify_by_llm(content).await {
                // 取较高的级别
                return std::cmp::max(rule_level, llm_level);
            }
        }
        
        rule_level
    }

    /// 获取敏感词脱敏建议
    pub fn get_redaction_suggestions(content: &str) -> Vec<(String, &'static str)> {
        let mut suggestions = Vec::new();
        let content_lower = content.to_lowercase();
        
        // 检测可能需要脱敏的内容
        for pattern in SENSITIVE_PATTERNS {
            for keyword in pattern.keywords {
                if content_lower.contains(&keyword.to_lowercase()) {
                    suggestions.push((keyword.to_string(), pattern.pattern_type));
                }
            }
        }
        
        suggestions
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_detect_credentials() {
        let content = "我的密码是 123456";
        let level = SecurityClassifier::classify(content);
        assert_eq!(level, SecurityLevel::Airgapped);
    }

    #[test]
    fn test_detect_financial() {
        let content = "这个月工资发了 10000";
        let level = SecurityClassifier::classify(content);
        assert_eq!(level, SecurityLevel::Secret);
    }

    #[test]
    fn test_public_content() {
        let content = "今天天气真好";
        let level = SecurityClassifier::classify(content);
        assert_eq!(level, SecurityLevel::Public);
    }
}

//! 模型路由器
//!
//! 根据任务类型和复杂度自动选择合适的模型级别

use crate::config::{ModelTier, ModelTierConfig};
use serde::{Deserialize, Serialize};

/// 任务类型 - 用于判断应该使用哪个级别的模型
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskType {
    /// 意图识别 - 使用初级模型
    IntentRecognition,
    /// 简单问答 - 使用初级模型
    SimpleQA,
    /// 搜索总结 - 使用中级模型
    SearchSummary,
    /// 普通对话 - 使用中级模型
    Conversation,
    /// 内容创建 - 使用中级模型
    ContentCreation,
    /// Agent 执行 - 根据复杂度判断
    AgentExecution,
    /// 复杂推理 - 使用高级模型
    ComplexReasoning,
    /// 多步骤任务 - 使用高级模型
    MultiStepTask,
}

impl TaskType {
    /// 获取任务类型的默认模型级别
    pub fn default_tier(&self) -> ModelTier {
        match self {
            TaskType::IntentRecognition => ModelTier::Basic,
            TaskType::SimpleQA => ModelTier::Basic,
            TaskType::SearchSummary => ModelTier::Standard,
            TaskType::Conversation => ModelTier::Standard,
            TaskType::ContentCreation => ModelTier::Standard,
            TaskType::AgentExecution => ModelTier::Standard, // 默认中级，可升级
            TaskType::ComplexReasoning => ModelTier::Advanced,
            TaskType::MultiStepTask => ModelTier::Advanced,
        }
    }
    
    pub fn description(&self) -> &'static str {
        match self {
            TaskType::IntentRecognition => "意图识别",
            TaskType::SimpleQA => "简单问答",
            TaskType::SearchSummary => "搜索总结",
            TaskType::Conversation => "普通对话",
            TaskType::ContentCreation => "内容创建",
            TaskType::AgentExecution => "Agent 执行",
            TaskType::ComplexReasoning => "复杂推理",
            TaskType::MultiStepTask => "多步骤任务",
        }
    }
}

/// 任务复杂度评估结果
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComplexityAssessment {
    /// 评估的复杂度分数 (0-100)
    pub score: u8,
    /// 推荐的模型级别
    pub recommended_tier: ModelTier,
    /// 评估原因
    pub reason: String,
}

/// 模型路由器
pub struct ModelRouter {
    config: ModelTierConfig,
}

impl ModelRouter {
    pub fn new(config: ModelTierConfig) -> Self {
        Self { config }
    }
    
    /// 根据任务类型选择模型
    pub fn select_model_for_task(&self, task_type: TaskType) -> &str {
        let tier = task_type.default_tier();
        self.get_model_for_tier(tier)
    }
    
    /// 根据模型级别获取模型名称
    pub fn get_model_for_tier(&self, tier: ModelTier) -> &str {
        match tier {
            ModelTier::Basic => &self.config.basic,
            ModelTier::Standard => &self.config.standard,
            ModelTier::Advanced => &self.config.advanced,
        }
    }
    
    /// 评估 Agent 任务的复杂度并返回推荐的模型级别
    pub fn assess_agent_complexity(&self, intent: &str, steps_count: usize) -> ComplexityAssessment {
        let mut score: u8 = 0;
        let mut reasons = Vec::new();
        
        // 基于步骤数量评估
        if steps_count > 5 {
            score += 40;
            reasons.push("多步骤任务(>5步)");
        } else if steps_count > 2 {
            score += 20;
            reasons.push("中等步骤数(3-5步)");
        }
        
        // 基于意图关键词评估
        let intent_lower = intent.to_lowercase();
        
        // 高复杂度关键词
        let advanced_keywords = ["分析", "推理", "规划", "策略", "复杂", "深度", "综合", "评估"];
        for keyword in advanced_keywords {
            if intent_lower.contains(keyword) {
                score += 15;
                reasons.push("包含高复杂度关键词");
                break;
            }
        }
        
        // 中等复杂度关键词
        let standard_keywords = ["总结", "搜索", "查找", "整理", "列出", "对比"];
        for keyword in standard_keywords {
            if intent_lower.contains(keyword) {
                score += 10;
                reasons.push("包含中等复杂度关键词");
                break;
            }
        }
        
        // 简单任务关键词
        let basic_keywords = ["记录", "保存", "添加", "创建", "删除"];
        for keyword in basic_keywords {
            if intent_lower.contains(keyword) {
                // 简单任务不加分
                reasons.push("简单操作任务");
                break;
            }
        }
        
        // 基于意图长度评估（长意图通常更复杂）
        if intent.len() > 100 {
            score += 10;
            reasons.push("详细的任务描述");
        }
        
        // 确定推荐级别
        let recommended_tier = if score >= 50 {
            ModelTier::Advanced
        } else if score >= 25 {
            ModelTier::Standard
        } else {
            ModelTier::Basic
        };
        
        ComplexityAssessment {
            score,
            recommended_tier,
            reason: if reasons.is_empty() {
                "默认评估".to_string()
            } else {
                reasons.join(", ")
            },
        }
    }
    
    /// 获取所有模型级别配置信息
    pub fn get_tier_info(&self) -> Vec<ModelTierInfo> {
        vec![
            ModelTierInfo {
                tier: ModelTier::Basic,
                model: self.config.basic.clone(),
                description: ModelTier::Basic.description().to_string(),
                use_cases: vec![
                    "意图识别".to_string(),
                    "简单问答".to_string(),
                    "快速响应".to_string(),
                ],
            },
            ModelTierInfo {
                tier: ModelTier::Standard,
                model: self.config.standard.clone(),
                description: ModelTier::Standard.description().to_string(),
                use_cases: vec![
                    "普通对话".to_string(),
                    "搜索总结".to_string(),
                    "内容创建".to_string(),
                ],
            },
            ModelTierInfo {
                tier: ModelTier::Advanced,
                model: self.config.advanced.clone(),
                description: ModelTier::Advanced.description().to_string(),
                use_cases: vec![
                    "复杂 Agent 任务".to_string(),
                    "深度推理".to_string(),
                    "多步骤规划".to_string(),
                ],
            },
        ]
    }
}

/// 模型级别信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelTierInfo {
    pub tier: ModelTier,
    pub model: String,
    pub description: String,
    pub use_cases: Vec<String>,
}

impl Default for ModelRouter {
    fn default() -> Self {
        Self::new(ModelTierConfig::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_task_type_tier() {
        assert_eq!(TaskType::IntentRecognition.default_tier(), ModelTier::Basic);
        assert_eq!(TaskType::Conversation.default_tier(), ModelTier::Standard);
        assert_eq!(TaskType::ComplexReasoning.default_tier(), ModelTier::Advanced);
    }
    
    #[test]
    fn test_complexity_assessment() {
        let router = ModelRouter::default();
        
        // 简单任务
        let simple = router.assess_agent_complexity("记录一个想法", 1);
        assert_eq!(simple.recommended_tier, ModelTier::Basic);
        
        // 复杂任务
        let complex = router.assess_agent_complexity("分析并推理用户行为模式，生成综合评估报告", 6);
        assert_eq!(complex.recommended_tier, ModelTier::Advanced);
    }
}


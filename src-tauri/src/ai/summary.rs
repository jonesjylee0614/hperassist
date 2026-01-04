//! 摘要生成
//! 
//! 使用 LLM 生成内容摘要、每日/每周总结

use crate::error::AppResult;
use crate::llm::cloud::bailian::{BailianClient, Message, get_api_key_from_env};

/// 摘要生成器
pub struct SummaryGenerator;

impl SummaryGenerator {
    /// 获取 LLM 客户端
    fn get_client() -> AppResult<BailianClient> {
        let api_key = get_api_key_from_env()
            .ok_or_else(|| crate::error::AppError::Internal("未设置 BAILIAN_API_KEY".to_string()))?;
        Ok(BailianClient::new(&api_key))
    }

    /// 生成单条内容的摘要
    pub async fn generate(content: &str) -> AppResult<String> {
        // 短内容不需要摘要
        if content.len() < 100 {
            return Ok(content.chars().take(50).collect::<String>() + if content.len() > 50 { "..." } else { "" });
        }

        let client = Self::get_client()?;
        
        let prompt = format!(
            r#"请为以下内容生成一句话摘要（不超过50字）：

{}

摘要："#,
            content
        );
        
        let messages = vec![
            Message {
                role: "user".to_string(),
                content: prompt,
            }
        ];
        
        let (response, _usage) = client.chat("qwen-turbo", messages, 0.3, Some(100)).await?;
        Ok(response.trim().to_string())
    }

    /// 生成每日总结
    /// 
    /// # Arguments
    /// * `entries` - 当天的所有 Entry 内容列表
    pub async fn daily_summary(entries: &[String]) -> AppResult<String> {
        if entries.is_empty() {
            return Ok("今天没有记录。".to_string());
        }

        let client = Self::get_client()?;
        
        // 合并所有条目
        let combined = entries.iter()
            .enumerate()
            .map(|(i, e)| format!("{}. {}", i + 1, e))
            .collect::<Vec<_>>()
            .join("\n\n");
        
        let prompt = format!(
            r#"请根据以下今日记录，生成一份简洁的每日总结（100-200字）。
包括：
1. 主要活动和成就
2. 情绪状态
3. 待办事项进展

今日记录：
{}

每日总结："#,
            combined
        );
        
        let messages = vec![
            Message {
                role: "user".to_string(),
                content: prompt,
            }
        ];
        
        let (response, _usage) = client.chat("qwen-plus", messages, 0.5, Some(500)).await?;
        Ok(response.trim().to_string())
    }

    /// 生成每周总结
    /// 
    /// # Arguments
    /// * `daily_summaries` - 一周的每日总结列表
    pub async fn weekly_summary(daily_summaries: &[String]) -> AppResult<String> {
        if daily_summaries.is_empty() {
            return Ok("本周没有记录。".to_string());
        }

        let client = Self::get_client()?;
        
        // 合并每日总结
        let combined = daily_summaries.iter()
            .enumerate()
            .map(|(i, s)| format!("第{}天: {}", i + 1, s))
            .collect::<Vec<_>>()
            .join("\n\n");
        
        let prompt = format!(
            r#"请根据以下每日总结，生成一份详细的每周回顾（200-400字）。
包括：
1. 本周主要成就
2. 模式和趋势分析
3. 情绪变化
4. 改进建议

每日总结：
{}

每周回顾："#,
            combined
        );
        
        let messages = vec![
            Message {
                role: "user".to_string(),
                content: prompt,
            }
        ];
        
        let (response, _usage) = client.chat("qwen-max", messages, 0.6, Some(800)).await?;
        Ok(response.trim().to_string())
    }

    /// 生成智能洞察
    /// 
    /// # Arguments
    /// * `entries` - 最近的 Entry 内容列表
    /// * `time_range` - 时间范围描述（如 "本周"、"本月"）
    pub async fn generate_insights(entries: &[String], time_range: &str) -> AppResult<Vec<String>> {
        if entries.is_empty() {
            return Ok(vec!["暂无足够数据生成洞察".to_string()]);
        }

        let client = Self::get_client()?;
        
        let combined = entries.iter()
            .take(50) // 最多取50条
            .enumerate()
            .map(|(i, e)| format!("{}. {}", i + 1, e.chars().take(200).collect::<String>()))
            .collect::<Vec<_>>()
            .join("\n");
        
        let prompt = format!(
            r#"请分析以下{}的记录，提取3-5条有价值的洞察。
每条洞察应该是：
- 具体可操作的建议
- 或者值得关注的模式
- 或者潜在的改进方向

记录内容：
{}

请用 JSON 数组格式返回洞察，每条是一个字符串，例如：
["洞察1", "洞察2", "洞察3"]

洞察："#,
            time_range, combined
        );
        
        let messages = vec![
            Message {
                role: "user".to_string(),
                content: prompt,
            }
        ];
        
        let (response, _usage) = client.chat("qwen-plus", messages, 0.5, Some(500)).await?;
        
        // 尝试解析 JSON
        match serde_json::from_str::<Vec<String>>(&response) {
            Ok(insights) => Ok(insights),
            Err(_) => {
                // 如果解析失败，尝试简单分割
                let insights: Vec<String> = response
                    .lines()
                    .filter(|l| !l.is_empty())
                    .map(|l| l.trim_start_matches(&['-', '•', '1', '2', '3', '4', '5', '.', ' '][..]).trim().to_string())
                    .filter(|l| !l.is_empty() && l.len() > 5)
                    .take(5)
                    .collect();
                Ok(insights)
            }
        }
    }
}

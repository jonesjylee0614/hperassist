//! 阿里云百炼 (DashScope) API 客户端
//! 兼容 OpenAI API 格式

use crate::error::{AppError, AppResult};
use serde::{Deserialize, Serialize};

/// 百炼 API 请求体
#[derive(Debug, Serialize)]
pub struct BailianRequest {
    pub model: String,
    pub messages: Vec<Message>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_tokens: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top_p: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stream: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    pub role: String,
    pub content: String,
}

/// 百炼 API 响应体
#[derive(Debug, Deserialize)]
pub struct BailianResponse {
    pub id: Option<String>,
    pub object: Option<String>,
    pub created: Option<i64>,
    pub model: Option<String>,
    pub choices: Vec<Choice>,
    pub usage: Option<Usage>,
}

#[derive(Debug, Deserialize)]
pub struct Choice {
    pub index: i32,
    pub message: Message,
    pub finish_reason: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Usage {
    pub prompt_tokens: i32,
    pub completion_tokens: i32,
    pub total_tokens: i32,
}

impl Default for Usage {
    fn default() -> Self {
        Self {
            prompt_tokens: 0,
            completion_tokens: 0,
            total_tokens: 0,
        }
    }
}

/// 百炼客户端
pub struct BailianClient {
    api_key: String,
    base_url: String,
    client: reqwest::Client,
}

impl BailianClient {
    /// 创建新的百炼客户端
    /// 
    /// # Arguments
    /// * `api_key` - 百炼 API Key (从环境变量 BAILIAN_API_KEY 获取)
    /// * `base_url` - API 基础 URL，默认为百炼兼容模式端点
    pub fn new(api_key: &str) -> Self {
        Self::with_base_url(
            api_key,
            "https://dashscope.aliyuncs.com/compatible-mode/v1",
        )
    }

    pub fn with_base_url(api_key: &str, base_url: &str) -> Self {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(120))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());

        Self {
            api_key: api_key.to_string(),
            base_url: base_url.trim_end_matches('/').to_string(),
            client,
        }
    }

    /// 发送聊天请求
    /// 
    /// # Arguments
    /// * `model` - 模型名称，如 "qwen-max", "qwen-plus", "qwen-turbo"
    /// * `messages` - 消息列表
    /// * `temperature` - 温度参数 (0.0-2.0)
    /// * `max_tokens` - 最大生成 token 数
    pub async fn chat(
        &self,
        model: &str,
        messages: Vec<Message>,
        temperature: f32,
        max_tokens: Option<i32>,
    ) -> AppResult<(String, Usage)> {
        let request = BailianRequest {
            model: model.to_string(),
            messages,
            max_tokens,
            temperature: Some(temperature),
            top_p: None,
            stream: Some(false),
        };

        let url = format!("{}/chat/completions", self.base_url);
        
        tracing::debug!("Bailian request to {}: {:?}", url, request.model);

        let response = self.client
            .post(&url)
            .header("Authorization", format!("Bearer {}", self.api_key))
            .header("Content-Type", "application/json")
            .json(&request)
            .send()
            .await
            .map_err(|e| AppError::LLM(format!("百炼请求失败: {}", e)))?;

        let status = response.status();
        if !status.is_success() {
            let error_text = response.text().await.unwrap_or_default();
            tracing::error!("Bailian API error: {} - {}", status, error_text);
            return Err(AppError::LLM(format!(
                "百炼 API 错误 ({}): {}",
                status, error_text
            )));
        }

        let data: BailianResponse = response.json().await.map_err(|e| {
            AppError::LLM(format!("解析百炼响应失败: {}", e))
        })?;

        let content = data
            .choices
            .first()
            .map(|c| c.message.content.clone())
            .unwrap_or_default();

        let usage = data.usage.unwrap_or_default();

        tracing::debug!(
            "Bailian response: {} tokens (prompt: {}, completion: {})",
            usage.total_tokens,
            usage.prompt_tokens,
            usage.completion_tokens
        );

        Ok((content, usage))
    }

    /// 检查 API 连接是否正常
    pub async fn health_check(&self) -> bool {
        // 发送一个简单的请求来检查连接
        let test_messages = vec![Message {
            role: "user".to_string(),
            content: "hi".to_string(),
        }];

        match self.chat("qwen-turbo", test_messages, 0.1, Some(10)).await {
            Ok(_) => true,
            Err(e) => {
                tracing::warn!("Bailian health check failed: {}", e);
                false
            }
        }
    }
}

/// 从环境变量获取百炼 API Key
pub fn get_api_key_from_env() -> Option<String> {
    std::env::var("BAILIAN_API_KEY").ok()
}

/// 可用的百炼模型
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BailianModel {
    /// Qwen-Max: 最强大的通义千问模型
    QwenMax,
    /// Qwen3-Max: 最新版最强大的通义千问模型
    Qwen3Max,
    /// Qwen-Plus: 平衡性能和成本
    QwenPlus,
    /// Qwen-Turbo: 快速响应，成本最低
    QwenTurbo,
    /// Qwen-Long: 支持超长上下文
    QwenLong,
}

impl BailianModel {
    pub fn as_str(&self) -> &'static str {
        match self {
            BailianModel::QwenMax => "qwen-max",
            BailianModel::Qwen3Max => "qwen3-max",
            BailianModel::QwenPlus => "qwen-plus",
            BailianModel::QwenTurbo => "qwen-turbo",
            BailianModel::QwenLong => "qwen-long",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s.to_lowercase().as_str() {
            "qwen-max" => Some(BailianModel::QwenMax),
            "qwen3-max" => Some(BailianModel::Qwen3Max),
            "qwen-plus" => Some(BailianModel::QwenPlus),
            "qwen-turbo" => Some(BailianModel::QwenTurbo),
            "qwen-long" => Some(BailianModel::QwenLong),
            _ => None,
        }
    }

    /// 获取所有可用模型
    pub fn all() -> Vec<Self> {
        vec![
            BailianModel::Qwen3Max,
            BailianModel::QwenMax,
            BailianModel::QwenPlus,
            BailianModel::QwenTurbo,
            BailianModel::QwenLong,
        ]
    }

    /// 获取模型描述
    pub fn description(&self) -> &'static str {
        match self {
            BailianModel::Qwen3Max => "最新版最强大的通义千问模型，适合复杂 Agent 任务",
            BailianModel::QwenMax => "强大的通义千问模型，适合复杂任务",
            BailianModel::QwenPlus => "平衡性能和成本，适合日常使用",
            BailianModel::QwenTurbo => "快速响应，成本最低，适合意图识别和简单任务",
            BailianModel::QwenLong => "支持超长上下文(最高1M tokens)",
        }
    }
    
    /// 获取模型的推荐用途
    pub fn recommended_usage(&self) -> &'static str {
        match self {
            BailianModel::Qwen3Max => "复杂 Agent 执行、深度推理、多步骤任务",
            BailianModel::QwenMax => "复杂推理、长文分析",
            BailianModel::QwenPlus => "日常对话、搜索总结、普通任务",
            BailianModel::QwenTurbo => "意图识别、简单问答、快速响应",
            BailianModel::QwenLong => "超长文档处理、多文档分析",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_model_from_str() {
        assert_eq!(BailianModel::from_str("qwen-max"), Some(BailianModel::QwenMax));
        assert_eq!(BailianModel::from_str("QWEN-MAX"), Some(BailianModel::QwenMax));
        assert_eq!(BailianModel::from_str("unknown"), None);
    }
}


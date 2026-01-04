//! LLM 相关命令

use serde::{Deserialize, Serialize};
use crate::error::{AppError, AppResult};
use crate::llm::cloud::bailian::{BailianClient, Message as BailianMessage, get_api_key_from_env, BailianModel};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LLMRequest {
    pub prompt: String,
    pub context: Option<Vec<String>>,
    #[serde(rename = "maxTokens")]
    pub max_tokens: Option<i32>,
    pub temperature: Option<f32>,
    pub provider: Option<String>,
    pub model: Option<String>,
    /// Ollama 服务端点（仅 local provider 使用）
    #[serde(rename = "ollamaEndpoint")]
    pub ollama_endpoint: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LLMResponse {
    pub content: String,
    pub model: String,
    pub provider: String,
    #[serde(rename = "tokensUsed")]
    pub tokens_used: TokensUsed,
    #[serde(rename = "finishReason")]
    pub finish_reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokensUsed {
    pub prompt: i32,
    pub completion: i32,
    pub total: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LLMAvailability {
    #[serde(rename = "localAvailable")]
    pub local_available: bool,
    #[serde(rename = "bailianAvailable")]
    pub bailian_available: bool,
    #[serde(rename = "localModels")]
    pub local_models: Vec<String>,
    #[serde(rename = "bailianModels")]
    pub bailian_models: Vec<String>,
}

#[tauri::command]
pub async fn chat_with_llm(
    request: LLMRequest,
) -> AppResult<LLMResponse> {
    // 默认使用百炼
    let provider = request.provider.as_deref().unwrap_or("bailian");
    
    match provider {
        "local" | "ollama" => call_local_llm(&request).await,
        "bailian" => call_bailian_llm(&request).await,
        _ => call_bailian_llm(&request).await,  // 默认使用百炼
    }
}

/// 调用本地 Ollama LLM
async fn call_local_llm(request: &LLMRequest) -> AppResult<LLMResponse> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(120))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new());
    
    // 支持自定义端点
    let endpoint = request.ollama_endpoint
        .as_deref()
        .unwrap_or("http://localhost:11434");
    
    // 支持自定义模型
    let model = request.model.as_deref().unwrap_or("qwen2.5:7b");
    
    let ollama_request = serde_json::json!({
        "model": model,
        "prompt": request.prompt,
        "stream": false,
        "options": {
            "temperature": request.temperature.unwrap_or(0.7),
            "num_predict": request.max_tokens.unwrap_or(2048),
        }
    });

    let url = format!("{}/api/generate", endpoint.trim_end_matches('/'));
    tracing::info!("Calling Ollama at {} with model: {}", url, model);

    match client
        .post(&url)
        .json(&ollama_request)
        .send()
        .await
    {
        Ok(response) => {
            if response.status().is_success() {
                let data: serde_json::Value = response.json().await
                    .map_err(|e| AppError::LLM(e.to_string()))?;
                
                let content = data["response"].as_str().unwrap_or("").to_string();
                
                // 提取 token 统计（如果有）
                let prompt_tokens = data["prompt_eval_count"].as_i64().unwrap_or(0) as i32;
                let completion_tokens = data["eval_count"].as_i64().unwrap_or(0) as i32;
                
                Ok(LLMResponse {
                    content,
                    model: model.to_string(),
                    provider: "local".to_string(),
                    tokens_used: TokensUsed {
                        prompt: prompt_tokens,
                        completion: completion_tokens,
                        total: prompt_tokens + completion_tokens,
                    },
                    finish_reason: "stop".to_string(),
                })
            } else {
                let error_text = response.text().await.unwrap_or_default();
                Err(AppError::LLM(format!("Ollama 请求失败: {}", error_text)))
            }
        }
        Err(e) => {
            tracing::warn!("Local LLM not available: {}", e);
            Err(AppError::LLM(format!("无法连接到 Ollama 服务 ({}): {}", endpoint, e)))
        }
    }
}

/// 调用百炼 LLM
async fn call_bailian_llm(request: &LLMRequest) -> AppResult<LLMResponse> {
    // 从环境变量获取 API Key
    let api_key = get_api_key_from_env()
        .ok_or_else(|| AppError::LLM("未设置 BAILIAN_API_KEY 环境变量".to_string()))?;
    
    let client = BailianClient::new(&api_key);
    
    // 构建消息
    let mut messages = Vec::new();
    
    // 添加系统消息（如果有上下文）
    if let Some(context) = &request.context {
        if !context.is_empty() {
            let system_content = format!(
                "以下是相关的上下文信息:\n\n{}\n\n请根据这些信息回答用户的问题。",
                context.join("\n\n")
            );
            messages.push(BailianMessage {
                role: "system".to_string(),
                content: system_content,
            });
        }
    }
    
    // 添加用户消息
    messages.push(BailianMessage {
        role: "user".to_string(),
        content: request.prompt.clone(),
    });
    
    // 使用指定的模型或默认模型 (qwen-max)
    let model = request.model.as_deref().unwrap_or("qwen-max");
    let temperature = request.temperature.unwrap_or(0.7);
    let max_tokens = request.max_tokens;
    
    tracing::info!("Calling Bailian LLM with model: {}", model);
    
    match client.chat(model, messages, temperature, max_tokens).await {
        Ok((content, usage)) => {
            Ok(LLMResponse {
                content,
                model: model.to_string(),
                provider: "bailian".to_string(),
                tokens_used: TokensUsed {
                    prompt: usage.prompt_tokens,
                    completion: usage.completion_tokens,
                    total: usage.total_tokens,
                },
                finish_reason: "stop".to_string(),
            })
        }
        Err(e) => {
            tracing::error!("Bailian LLM call failed: {}", e);
            Err(e)
        }
    }
}

#[tauri::command]
pub async fn check_llm_availability() -> AppResult<LLMAvailability> {
    check_llm_availability_with_endpoint(None).await
}

/// 检查 LLM 可用性（支持自定义 Ollama 端点）
pub async fn check_llm_availability_with_endpoint(
    ollama_endpoint: Option<&str>,
) -> AppResult<LLMAvailability> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(5))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new());
    
    let endpoint = ollama_endpoint.unwrap_or("http://localhost:11434");
    let tags_url = format!("{}/api/tags", endpoint.trim_end_matches('/'));
    
    // 检查 Ollama 并获取实际模型列表
    let (local_available, local_models) = match client
        .get(&tags_url)
        .send()
        .await
    {
        Ok(response) if response.status().is_success() => {
            match response.json::<serde_json::Value>().await {
                Ok(data) => {
                    let models = data["models"]
                        .as_array()
                        .map(|arr| {
                            arr.iter()
                                .filter_map(|m| m["name"].as_str().map(|s| s.to_string()))
                                .collect::<Vec<_>>()
                        })
                        .unwrap_or_default();
                    (true, models)
                }
                Err(_) => (true, vec![])
            }
        }
        _ => (false, vec![]),
    };

    // 检查百炼 API Key 是否设置
    let bailian_available = get_api_key_from_env().is_some();
    
    // 百炼可用模型列表
    let bailian_models = if bailian_available {
        BailianModel::all()
            .iter()
            .map(|m| m.as_str().to_string())
            .collect()
    } else {
        vec![]
    };

    Ok(LLMAvailability {
        local_available,
        bailian_available,
        local_models,
        bailian_models,
    })
}

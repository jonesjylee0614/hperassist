//! Ollama 本地模型客户端

use crate::error::{AppError, AppResult};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize)]
pub struct OllamaRequest {
    pub model: String,
    pub prompt: String,
    pub stream: bool,
    pub options: OllamaOptions,
}

#[derive(Debug, Serialize)]
pub struct OllamaOptions {
    pub temperature: f32,
    pub num_predict: i32,
}

#[derive(Debug, Deserialize)]
pub struct OllamaResponse {
    pub response: String,
    pub done: bool,
}

pub struct OllamaClient {
    endpoint: String,
    client: reqwest::Client,
}

impl OllamaClient {
    pub fn new(endpoint: &str) -> Self {
        Self {
            endpoint: endpoint.to_string(),
            client: reqwest::Client::new(),
        }
    }

    pub async fn generate(&self, model: &str, prompt: &str, temperature: f32) -> AppResult<String> {
        let request = OllamaRequest {
            model: model.to_string(),
            prompt: prompt.to_string(),
            stream: false,
            options: OllamaOptions {
                temperature,
                num_predict: 2048,
            },
        };

        let response = self.client
            .post(format!("{}/api/generate", self.endpoint))
            .json(&request)
            .send()
            .await
            .map_err(|e| AppError::LLM(e.to_string()))?;

        if !response.status().is_success() {
            return Err(AppError::LLM(format!("Ollama request failed: {}", response.status())));
        }

        let data: OllamaResponse = response.json().await
            .map_err(|e| AppError::LLM(e.to_string()))?;

        Ok(data.response)
    }

    pub async fn list_models(&self) -> AppResult<Vec<String>> {
        let response = self.client
            .get(format!("{}/api/tags", self.endpoint))
            .send()
            .await
            .map_err(|e| AppError::LLM(e.to_string()))?;

        if !response.status().is_success() {
            return Ok(vec![]);
        }

        let data: serde_json::Value = response.json().await
            .map_err(|e| AppError::LLM(e.to_string()))?;

        let models = data["models"]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|m| m["name"].as_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default();

        Ok(models)
    }
}


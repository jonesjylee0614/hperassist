//! Job 执行器 - 实际执行 Job 的逻辑

use crate::error::{AppError, AppResult};
use crate::db::Database;
use super::types::{Job, JobType, JobProgress};
use std::sync::Arc;

/// Job 执行器
pub struct JobExecutor {
    /// 数据库连接
    db: Option<Arc<Database>>,
}

impl JobExecutor {
    /// 创建执行器
    pub fn new(db: Option<Arc<Database>>) -> Self {
        Self { db }
    }

    /// 执行 Job
    pub async fn execute(
        &self, 
        job: &Job,
        progress_callback: impl Fn(JobProgress) + Send + 'static,
    ) -> AppResult<serde_json::Value> {
        match &job.job_type {
            JobType::LlmChat { prompt, context, max_tokens, temperature, provider, model } => {
                self.execute_llm_chat(
                    prompt.clone(),
                    context.clone(),
                    *max_tokens,
                    *temperature,
                    provider.clone(),
                    model.clone(),
                    progress_callback,
                ).await
            }
            JobType::LlmCheckAvailability => {
                self.execute_llm_check_availability().await
            }
            JobType::Search { query, filters } => {
                self.execute_search(query.clone(), filters.clone()).await
            }
            JobType::AiClassify { content } => {
                self.execute_ai_classify(content.clone()).await
            }
            JobType::AiSummarize { content } => {
                self.execute_ai_summarize(content.clone()).await
            }
            JobType::AiExtractEntities { content } => {
                self.execute_ai_extract_entities(content.clone()).await
            }
            JobType::ComputeInsights => {
                self.execute_compute_insights().await
            }
            JobType::SyncPush { entries } => {
                self.execute_sync_push(entries.clone()).await
            }
            JobType::SyncPull { since_seq } => {
                self.execute_sync_pull(*since_seq).await
            }
            JobType::IndexBuild { entry_ids } => {
                self.execute_index_build(entry_ids.clone(), progress_callback).await
            }
            JobType::EmbeddingGenerate { texts } => {
                self.execute_embedding_generate(texts.clone(), progress_callback).await
            }
        }
    }

    /// 执行 LLM 对话
    async fn execute_llm_chat(
        &self,
        prompt: String,
        context: Option<Vec<String>>,
        max_tokens: Option<i32>,
        temperature: Option<f32>,
        provider: Option<String>,
        model: Option<String>,
        progress_callback: impl Fn(JobProgress) + Send + 'static,
    ) -> AppResult<serde_json::Value> {
        use crate::commands::llm::{chat_with_llm, LLMRequest};

        // 报告开始
        progress_callback(JobProgress {
            current_step: Some("正在连接 LLM 服务...".to_string()),
            percentage: Some(10.0),
            ..Default::default()
        });

        let request = LLMRequest {
            prompt,
            context,
            max_tokens,
            temperature,
            provider,
            model,
            ollama_endpoint: None,
        };

        // 报告处理中
        progress_callback(JobProgress {
            current_step: Some("等待 LLM 响应...".to_string()),
            percentage: Some(50.0),
            ..Default::default()
        });

        let response = chat_with_llm(request).await?;

        // 报告完成
        progress_callback(JobProgress {
            current_step: Some("完成".to_string()),
            percentage: Some(100.0),
            ..Default::default()
        });

        Ok(serde_json::to_value(response)?)
    }

    /// 执行 LLM 可用性检查
    async fn execute_llm_check_availability(&self) -> AppResult<serde_json::Value> {
        use crate::commands::llm::check_llm_availability;
        let response = check_llm_availability().await?;
        Ok(serde_json::to_value(response)?)
    }

    /// 执行搜索
    async fn execute_search(
        &self,
        query: String,
        _filters: Option<serde_json::Value>,
    ) -> AppResult<serde_json::Value> {
        // 搜索逻辑需要数据库
        let db = self.db.as_ref()
            .ok_or_else(|| AppError::Internal("数据库未初始化".to_string()))?;
        
        let conn = db.get_conn()?;
        let start = std::time::Instant::now();
        
        // 简单搜索实现
        let sql = "SELECT id, content_cipher, entry_type, created_at 
                   FROM entries 
                   WHERE status = 'active' 
                   ORDER BY created_at DESC 
                   LIMIT 50";
        
        let mut stmt = conn.prepare(sql)?;
        let results: Vec<serde_json::Value> = stmt.query_map([], |row| {
            let id: String = row.get(0)?;
            let entry_type: String = row.get(2)?;
            let created_at: i64 = row.get(3)?;
            
            Ok(serde_json::json!({
                "id": id,
                "type": "entry",
                "title": format!("Entry - {}", entry_type),
                "snippet": "[搜索结果预览]",
                "score": 0.8,
                "highlights": [query.clone()],
                "createdAt": created_at,
            }))
        })?.filter_map(|r| r.ok()).collect();

        let took = start.elapsed().as_millis() as i64;

        Ok(serde_json::json!({
            "results": results,
            "total": results.len(),
            "took": took,
            "query": query,
        }))
    }

    /// 执行 AI 分类
    async fn execute_ai_classify(&self, _content: String) -> AppResult<serde_json::Value> {
        // TODO: 实际调用 AI 分类
        // 目前返回模拟结果
        Ok(serde_json::json!({
            "category": "idea",
            "confidence": 0.85,
            "suggestedTags": ["技术", "产品"]
        }))
    }

    /// 执行 AI 摘要
    async fn execute_ai_summarize(&self, content: String) -> AppResult<serde_json::Value> {
        // TODO: 实际调用 LLM 生成摘要
        Ok(serde_json::json!({
            "summary": format!("这是一段关于 {} 的内容...", &content[..content.len().min(20)]),
            "keywords": ["关键词1", "关键词2"]
        }))
    }

    /// 执行 AI 实体提取
    async fn execute_ai_extract_entities(&self, _content: String) -> AppResult<serde_json::Value> {
        // TODO: 实际调用 NER
        Ok(serde_json::json!({
            "entities": [
                {"type": "person", "text": "张三", "start": 0, "end": 2},
            ]
        }))
    }

    /// 执行洞察计算
    async fn execute_compute_insights(&self) -> AppResult<serde_json::Value> {
        // TODO: 实际从数据库聚合
        Ok(serde_json::json!({
            "totalEntries": 128,
            "totalTasks": 45,
            "completedTasks": 32,
            "entriesByType": {
                "idea": 45,
                "task": 38,
                "diary": 25,
                "knowledge": 15,
                "emotion": 5
            },
            "recentTopics": ["产品设计", "技术架构", "个人成长", "AI 应用"],
            "patterns": [
                "你在下午 3-5 点的创造力最强",
                "本周比上周多记录了 23% 的想法",
                "有 3 个任务已经逾期，建议优先处理"
            ],
            "weeklyStats": [
                {"date": "周一", "count": 12},
                {"date": "周二", "count": 8},
                {"date": "周三", "count": 15},
                {"date": "周四", "count": 10},
                {"date": "周五", "count": 18},
                {"date": "周六", "count": 5},
                {"date": "周日", "count": 7}
            ]
        }))
    }

    /// 执行同步推送
    async fn execute_sync_push(&self, _entries: Vec<String>) -> AppResult<serde_json::Value> {
        // TODO: 实际同步逻辑
        Ok(serde_json::json!({
            "success": true,
            "pushed": 0
        }))
    }

    /// 执行同步拉取
    async fn execute_sync_pull(&self, _since_seq: i64) -> AppResult<serde_json::Value> {
        // TODO: 实际同步逻辑
        Ok(serde_json::json!({
            "success": true,
            "pulled": 0,
            "latestSeq": 0
        }))
    }

    /// 执行索引构建
    async fn execute_index_build(
        &self,
        entry_ids: Option<Vec<String>>,
        progress_callback: impl Fn(JobProgress) + Send + 'static,
    ) -> AppResult<serde_json::Value> {
        // 模拟索引构建过程
        let total = entry_ids.as_ref().map(|v| v.len()).unwrap_or(100);
        
        for i in 0..total {
            progress_callback(JobProgress {
                current_step: Some(format!("正在索引 {}/{}", i + 1, total)),
                total_steps: Some(total as u32),
                current_step_index: Some(i as u32),
                percentage: Some((i as f32 / total as f32) * 100.0),
                partial_result: None,
            });
            
            // 模拟索引操作
            tokio::time::sleep(tokio::time::Duration::from_millis(10)).await;
        }

        Ok(serde_json::json!({
            "success": true,
            "indexed": total
        }))
    }

    /// 执行嵌入向量生成
    async fn execute_embedding_generate(
        &self,
        texts: Vec<String>,
        progress_callback: impl Fn(JobProgress) + Send + 'static,
    ) -> AppResult<serde_json::Value> {
        let total = texts.len();
        let mut embeddings = Vec::new();

        for (i, _text) in texts.iter().enumerate() {
            progress_callback(JobProgress {
                current_step: Some(format!("生成嵌入 {}/{}", i + 1, total)),
                total_steps: Some(total as u32),
                current_step_index: Some(i as u32),
                percentage: Some((i as f32 / total as f32) * 100.0),
                partial_result: None,
            });

            // TODO: 实际调用嵌入模型
            // 目前返回模拟向量
            embeddings.push(vec![0.0f32; 384]);
            
            tokio::time::sleep(tokio::time::Duration::from_millis(10)).await;
        }

        Ok(serde_json::json!({
            "success": true,
            "count": embeddings.len(),
            "dimension": 384
        }))
    }
}


//! Job 系统相关命令
//!
//! 所有慢操作都应该通过 Job 系统执行，UI 提交 Job 后立即返回 job_id。

use tauri::State;
use std::sync::Arc;
use crate::job::{JobManager, Job, JobStatus, JobType, JobPriority, SubmitJobRequest, SubmitJobResponse};
use crate::error::AppResult;

/// 提交 Job
#[tauri::command]
pub async fn submit_job(
    job_manager: State<'_, Arc<JobManager>>,
    request: SubmitJobRequest,
) -> AppResult<SubmitJobResponse> {
    tracing::info!("[Tauri Command] submit_job called with job_type: {:?}", request.job_type.name());
    tracing::debug!("[Tauri Command] submit_job full request: {:?}", request);
    
    let job_id = job_manager.submit(request.job_type, request.priority).await?;
    
    tracing::info!("[Tauri Command] submit_job success, job_id: {}", job_id);
    
    Ok(SubmitJobResponse {
        job_id,
        status: JobStatus::Queued,
    })
}

/// 获取 Job 状态
#[tauri::command]
pub async fn get_job(
    job_manager: State<'_, Arc<JobManager>>,
    job_id: String,
) -> AppResult<Option<Job>> {
    tracing::debug!("[Tauri Command] get_job called, job_id: {}", job_id);
    let result = job_manager.get_job(&job_id);
    if let Some(ref job) = result {
        tracing::debug!("[Tauri Command] get_job result: status={:?}", job.status);
    }
    Ok(result)
}

/// 获取所有 Job
#[tauri::command]
pub async fn get_jobs(
    job_manager: State<'_, Arc<JobManager>>,
    status: Option<String>,
) -> AppResult<Vec<Job>> {
    if let Some(status_str) = status {
        let status = match status_str.as_str() {
            "queued" => JobStatus::Queued,
            "running" => JobStatus::Running,
            "done" => JobStatus::Done,
            "failed" => JobStatus::Failed,
            "cancelled" => JobStatus::Cancelled,
            _ => return Ok(job_manager.get_all_jobs()),
        };
        Ok(job_manager.get_jobs_by_status(status))
    } else {
        Ok(job_manager.get_all_jobs())
    }
}

/// 取消 Job
#[tauri::command]
pub async fn cancel_job(
    job_manager: State<'_, Arc<JobManager>>,
    job_id: String,
) -> AppResult<()> {
    job_manager.cancel(&job_id).await
}

/// 等待 Job 完成并获取结果
#[tauri::command]
pub async fn wait_for_job(
    job_manager: State<'_, Arc<JobManager>>,
    job_id: String,
    timeout_secs: Option<u64>,
) -> AppResult<Job> {
    job_manager.wait_for(&job_id, timeout_secs.unwrap_or(120)).await
}

/// 获取 Job 统计信息
#[tauri::command]
pub async fn get_job_stats(
    job_manager: State<'_, Arc<JobManager>>,
) -> AppResult<crate::job::JobStoreStats> {
    Ok(job_manager.stats())
}

// ============================================================================
// 便捷命令 - 提交特定类型的 Job 并立即返回 job_id
// ============================================================================

/// 提交 LLM 对话 Job
#[tauri::command]
pub async fn submit_llm_chat(
    job_manager: State<'_, Arc<JobManager>>,
    prompt: String,
    context: Option<Vec<String>>,
    max_tokens: Option<i32>,
    temperature: Option<f32>,
    provider: Option<String>,
    model: Option<String>,
) -> AppResult<SubmitJobResponse> {
    let job_type = JobType::LlmChat {
        prompt,
        context,
        max_tokens,
        temperature,
        provider,
        model,
    };
    
    let job_id = job_manager.submit(job_type, JobPriority::High).await?;
    
    Ok(SubmitJobResponse {
        job_id,
        status: JobStatus::Queued,
    })
}

/// 提交搜索 Job
#[tauri::command]
pub async fn submit_search(
    job_manager: State<'_, Arc<JobManager>>,
    query: String,
    filters: Option<serde_json::Value>,
) -> AppResult<SubmitJobResponse> {
    let job_type = JobType::Search { query, filters };
    let job_id = job_manager.submit(job_type, JobPriority::High).await?;
    
    Ok(SubmitJobResponse {
        job_id,
        status: JobStatus::Queued,
    })
}

/// 提交洞察计算 Job
#[tauri::command]
pub async fn submit_compute_insights(
    job_manager: State<'_, Arc<JobManager>>,
) -> AppResult<SubmitJobResponse> {
    let job_type = JobType::ComputeInsights;
    let job_id = job_manager.submit(job_type, JobPriority::Normal).await?;
    
    Ok(SubmitJobResponse {
        job_id,
        status: JobStatus::Queued,
    })
}

// ============================================================================
// 兼容旧 API - 同步执行 (内部转为 Job)
// 这些 API 保留给需要立即获取结果的场景，但内部已经 Job 化
// ============================================================================

/// LLM 对话 (同步，兼容旧 API)
/// 注意: 这个函数内部会创建 Job 并等待完成
#[tauri::command]
pub async fn chat_with_llm_sync(
    job_manager: State<'_, Arc<JobManager>>,
    request: crate::commands::llm::LLMRequest,
) -> AppResult<crate::commands::llm::LLMResponse> {
    let job_type = JobType::LlmChat {
        prompt: request.prompt,
        context: request.context,
        max_tokens: request.max_tokens,
        temperature: request.temperature,
        provider: request.provider,
        model: request.model,
    };
    
    let result = job_manager.execute_sync(job_type).await?;
    let response: crate::commands::llm::LLMResponse = serde_json::from_value(result)?;
    Ok(response)
}


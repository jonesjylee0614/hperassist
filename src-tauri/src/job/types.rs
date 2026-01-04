//! Job 类型定义

use serde::{Deserialize, Serialize};
use std::time::SystemTime;

/// Job 唯一标识符
pub type JobId = String;

/// Job 状态
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobStatus {
    /// 已排队等待执行
    Queued,
    /// 正在执行
    Running,
    /// 执行完成
    Done,
    /// 执行失败
    Failed,
    /// 已取消
    Cancelled,
}

/// Job 类型 - 所有可异步执行的操作
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum JobType {
    /// LLM 对话
    LlmChat {
        prompt: String,
        context: Option<Vec<String>>,
        max_tokens: Option<i32>,
        temperature: Option<f32>,
        provider: Option<String>,
        model: Option<String>,
    },
    /// LLM 可用性检查
    LlmCheckAvailability,
    /// 全文搜索
    Search {
        query: String,
        filters: Option<serde_json::Value>,
    },
    /// AI 内容分类
    AiClassify {
        content: String,
    },
    /// AI 摘要生成
    AiSummarize {
        content: String,
    },
    /// AI 实体提取
    AiExtractEntities {
        content: String,
    },
    /// 数据洞察统计
    ComputeInsights,
    /// 同步推送
    SyncPush {
        entries: Vec<String>,
    },
    /// 同步拉取
    SyncPull {
        since_seq: i64,
    },
    /// 向量索引构建
    IndexBuild {
        entry_ids: Option<Vec<String>>,
    },
    /// 嵌入向量生成
    EmbeddingGenerate {
        texts: Vec<String>,
    },
}

impl JobType {
    /// 获取 Job 类型名称
    pub fn name(&self) -> &'static str {
        match self {
            JobType::LlmChat { .. } => "llm_chat",
            JobType::LlmCheckAvailability => "llm_check_availability",
            JobType::Search { .. } => "search",
            JobType::AiClassify { .. } => "ai_classify",
            JobType::AiSummarize { .. } => "ai_summarize",
            JobType::AiExtractEntities { .. } => "ai_extract_entities",
            JobType::ComputeInsights => "compute_insights",
            JobType::SyncPush { .. } => "sync_push",
            JobType::SyncPull { .. } => "sync_pull",
            JobType::IndexBuild { .. } => "index_build",
            JobType::EmbeddingGenerate { .. } => "embedding_generate",
        }
    }

    /// 估算超时时间(秒)
    pub fn estimated_timeout_secs(&self) -> u64 {
        match self {
            JobType::LlmChat { .. } => 120,      // LLM 可能需要较长时间
            JobType::LlmCheckAvailability => 10,
            JobType::Search { .. } => 30,
            JobType::AiClassify { .. } => 60,
            JobType::AiSummarize { .. } => 60,
            JobType::AiExtractEntities { .. } => 60,
            JobType::ComputeInsights => 30,
            JobType::SyncPush { .. } => 60,
            JobType::SyncPull { .. } => 60,
            JobType::IndexBuild { .. } => 300,   // 索引构建可能很慢
            JobType::EmbeddingGenerate { .. } => 120,
        }
    }
}

/// Job 优先级
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum JobPriority {
    /// 低优先级 - 后台任务
    Low = 0,
    /// 普通优先级
    Normal = 1,
    /// 高优先级 - 用户直接触发
    High = 2,
    /// 紧急 - 立即执行
    Urgent = 3,
}

impl Default for JobPriority {
    fn default() -> Self {
        JobPriority::Normal
    }
}

/// Job 进度信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobProgress {
    /// 当前步骤
    pub current_step: Option<String>,
    /// 总步骤数
    pub total_steps: Option<u32>,
    /// 当前步骤索引
    pub current_step_index: Option<u32>,
    /// 百分比进度 (0-100)
    pub percentage: Option<f32>,
    /// 增量结果 (用于流式输出)
    pub partial_result: Option<serde_json::Value>,
}

impl Default for JobProgress {
    fn default() -> Self {
        Self {
            current_step: None,
            total_steps: None,
            current_step_index: None,
            percentage: None,
            partial_result: None,
        }
    }
}

/// Job 定义
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Job {
    /// 唯一标识
    pub id: JobId,
    /// Job 类型及参数
    pub job_type: JobType,
    /// 状态
    pub status: JobStatus,
    /// 优先级
    pub priority: JobPriority,
    /// 进度
    pub progress: JobProgress,
    /// 结果 (完成时)
    pub result: Option<serde_json::Value>,
    /// 错误信息 (失败时)
    pub error: Option<String>,
    /// 创建时间 (毫秒时间戳)
    pub created_at: i64,
    /// 开始执行时间
    pub started_at: Option<i64>,
    /// 完成时间
    pub completed_at: Option<i64>,
    /// 重试次数
    pub retry_count: u32,
    /// 最大重试次数
    pub max_retries: u32,
}

impl Job {
    /// 创建新 Job
    pub fn new(job_type: JobType, priority: JobPriority) -> Self {
        let now = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64;
        
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            job_type,
            status: JobStatus::Queued,
            priority,
            progress: JobProgress::default(),
            result: None,
            error: None,
            created_at: now,
            started_at: None,
            completed_at: None,
            retry_count: 0,
            max_retries: 3,
        }
    }

    /// 标记为运行中
    pub fn mark_running(&mut self) {
        let now = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64;
        self.status = JobStatus::Running;
        self.started_at = Some(now);
    }

    /// 标记为完成
    pub fn mark_done(&mut self, result: serde_json::Value) {
        let now = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64;
        self.status = JobStatus::Done;
        self.result = Some(result);
        self.completed_at = Some(now);
        self.progress.percentage = Some(100.0);
    }

    /// 标记为失败
    pub fn mark_failed(&mut self, error: String) {
        let now = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64;
        self.status = JobStatus::Failed;
        self.error = Some(error);
        self.completed_at = Some(now);
    }

    /// 更新进度
    pub fn update_progress(&mut self, progress: JobProgress) {
        self.progress = progress;
    }

    /// 是否可以重试
    pub fn can_retry(&self) -> bool {
        self.retry_count < self.max_retries
    }

    /// 执行时长(毫秒)
    pub fn duration_ms(&self) -> Option<i64> {
        match (self.started_at, self.completed_at) {
            (Some(start), Some(end)) => Some(end - start),
            (Some(start), None) => {
                let now = SystemTime::now()
                    .duration_since(SystemTime::UNIX_EPOCH)
                    .unwrap()
                    .as_millis() as i64;
                Some(now - start)
            }
            _ => None,
        }
    }
}

/// Job 提交请求
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubmitJobRequest {
    pub job_type: JobType,
    #[serde(default)]
    pub priority: JobPriority,
}

/// Job 提交响应
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubmitJobResponse {
    pub job_id: JobId,
    pub status: JobStatus,
}

/// Job 查询请求
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobQueryRequest {
    pub job_ids: Option<Vec<JobId>>,
    pub status: Option<Vec<JobStatus>>,
    pub job_type: Option<String>,
    pub limit: Option<u32>,
}

/// Job 事件 - 用于推送给 UI
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum JobEvent {
    /// Job 已创建
    Created { job: Job },
    /// Job 开始执行
    Started { job_id: JobId },
    /// Job 进度更新
    Progress { job_id: JobId, progress: JobProgress },
    /// Job 完成
    Completed { job_id: JobId, result: serde_json::Value },
    /// Job 失败
    Failed { job_id: JobId, error: String },
    /// Job 取消
    Cancelled { job_id: JobId },
}

impl JobEvent {
    /// 获取事件对应的 job_id
    pub fn job_id(&self) -> &JobId {
        match self {
            JobEvent::Created { job } => &job.id,
            JobEvent::Started { job_id } => job_id,
            JobEvent::Progress { job_id, .. } => job_id,
            JobEvent::Completed { job_id, .. } => job_id,
            JobEvent::Failed { job_id, .. } => job_id,
            JobEvent::Cancelled { job_id } => job_id,
        }
    }
}


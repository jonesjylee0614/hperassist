//! Job 管理器 - 核心调度引擎

use std::sync::Arc;
use tokio::sync::{broadcast, mpsc, RwLock};
use crate::db::Database;
use crate::error::AppResult;
use super::types::{Job, JobId, JobStatus, JobType, JobPriority, JobProgress, JobEvent};
use super::store::JobStore;
use super::executor::JobExecutor;

/// 最大并发 Job 数
const MAX_CONCURRENT_JOBS: usize = 4;

/// Job 管理器
pub struct JobManager {
    /// Job 存储
    store: Arc<JobStore>,
    /// 事件广播器 (UI 订阅)
    event_tx: broadcast::Sender<JobEvent>,
    /// 数据库 (可选，用于 Job 执行)
    db: Option<Arc<Database>>,
    /// 是否正在运行
    running: Arc<RwLock<bool>>,
    /// 任务提交通道
    job_tx: mpsc::Sender<Job>,
}

impl JobManager {
    /// 创建新的 Job 管理器
    pub fn new(db: Option<Arc<Database>>) -> Self {
        let (event_tx, _) = broadcast::channel(1024);
        let (job_tx, job_rx) = mpsc::channel(256);
        let store = Arc::new(JobStore::new());
        let running = Arc::new(RwLock::new(true));

        let manager = Self {
            store: store.clone(),
            event_tx: event_tx.clone(),
            db: db.clone(),
            running: running.clone(),
            job_tx,
        };

        // 启动后台工作线程
        manager.spawn_worker(job_rx, store, event_tx, db, running);

        manager
    }

    /// 启动后台 worker
    /// 
    /// 注意: 此方法在独立线程中创建 Tokio 运行时，
    /// 因为 Tauri 的 setup 回调不在异步上下文中运行。
    fn spawn_worker(
        &self,
        mut job_rx: mpsc::Receiver<Job>,
        store: Arc<JobStore>,
        event_tx: broadcast::Sender<JobEvent>,
        db: Option<Arc<Database>>,
        running: Arc<RwLock<bool>>,
    ) {
        // 在独立线程中创建 Tokio 运行时并运行 worker
        std::thread::spawn(move || {
            // 创建新的 Tokio 运行时
            let rt = match tokio::runtime::Runtime::new() {
                Ok(rt) => rt,
                Err(e) => {
                    tracing::error!("Failed to create Tokio runtime for JobManager: {}", e);
                    return;
                }
            };
            
            rt.block_on(async move {
                let _executor = JobExecutor::new(db);
                let semaphore = Arc::new(tokio::sync::Semaphore::new(MAX_CONCURRENT_JOBS));

                loop {
                    // 检查是否应该停止
                    if !*running.read().await {
                        tracing::info!("JobManager worker shutting down");
                        break;
                    }
                    
                    // 等待新 Job 或检查队列
                    tokio::select! {
                        Some(job) = job_rx.recv() => {
                            let permit = semaphore.clone().acquire_owned().await.unwrap();
                            let store = store.clone();
                            let event_tx = event_tx.clone();
                            let executor = JobExecutor::new(None); // TODO: 共享 executor

                            tokio::spawn(async move {
                                Self::execute_job(job, store, event_tx, executor).await;
                                drop(permit);
                            });
                        }
                        _ = tokio::time::sleep(tokio::time::Duration::from_millis(100)) => {
                            // 定期清理已完成的 Job
                            store.cleanup_completed(100);
                        }
                    }
                }
            });
            
            tracing::info!("JobManager worker thread exited");
        });
    }

    /// 执行单个 Job
    async fn execute_job(
        mut job: Job,
        store: Arc<JobStore>,
        event_tx: broadcast::Sender<JobEvent>,
        executor: JobExecutor,
    ) {
        let job_id = job.id.clone();

        // 标记开始执行
        job.mark_running();
        store.update(job.clone());
        let _ = event_tx.send(JobEvent::Started { job_id: job_id.clone() });

        // 创建进度回调
        let progress_tx = event_tx.clone();
        let progress_job_id = job_id.clone();
        let progress_store = store.clone();
        let progress_callback = move |progress: JobProgress| {
            progress_store.update_progress(&progress_job_id, progress.clone());
            let _ = progress_tx.send(JobEvent::Progress { 
                job_id: progress_job_id.clone(), 
                progress 
            });
        };

        // 执行 Job
        match executor.execute(&job, progress_callback).await {
            Ok(result) => {
                job.mark_done(result.clone());
                store.update(job);
                let _ = event_tx.send(JobEvent::Completed { 
                    job_id, 
                    result 
                });
            }
            Err(e) => {
                let error_msg = e.to_string();
                job.mark_failed(error_msg.clone());
                store.update(job);
                let _ = event_tx.send(JobEvent::Failed { 
                    job_id, 
                    error: error_msg 
                });
            }
        }
    }

    /// 提交 Job
    pub async fn submit(&self, job_type: JobType, priority: JobPriority) -> AppResult<JobId> {
        let job = Job::new(job_type, priority);
        let job_id = job.id.clone();

        // 存储 Job
        self.store.insert(job.clone());

        // 发送创建事件
        let _ = self.event_tx.send(JobEvent::Created { job: job.clone() });

        // 发送到执行队列
        self.job_tx.send(job).await
            .map_err(|e| crate::error::AppError::Internal(format!("Failed to submit job: {}", e)))?;

        Ok(job_id)
    }

    /// 获取 Job 状态
    pub fn get_job(&self, job_id: &JobId) -> Option<Job> {
        self.store.get(job_id)
    }

    /// 获取所有 Job
    pub fn get_all_jobs(&self) -> Vec<Job> {
        self.store.get_all()
    }

    /// 获取指定状态的 Job
    pub fn get_jobs_by_status(&self, status: JobStatus) -> Vec<Job> {
        self.store.get_by_status(status)
    }

    /// 取消 Job
    pub async fn cancel(&self, job_id: &JobId) -> AppResult<()> {
        if let Some(mut job) = self.store.get(job_id) {
            if job.status == JobStatus::Queued {
                job.status = JobStatus::Cancelled;
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::SystemTime::UNIX_EPOCH)
                    .unwrap()
                    .as_millis() as i64;
                job.completed_at = Some(now);
                self.store.update(job);
                let _ = self.event_tx.send(JobEvent::Cancelled { job_id: job_id.clone() });
            }
        }
        Ok(())
    }

    /// 订阅事件
    pub fn subscribe(&self) -> broadcast::Receiver<JobEvent> {
        self.event_tx.subscribe()
    }

    /// 等待 Job 完成
    pub async fn wait_for(&self, job_id: &JobId, timeout_secs: u64) -> AppResult<Job> {
        let mut receiver = self.subscribe();
        let start = std::time::Instant::now();

        loop {
            // 检查超时
            if start.elapsed().as_secs() > timeout_secs {
                return Err(crate::error::AppError::Internal("Job timeout".to_string()));
            }

            // 检查当前状态
            if let Some(job) = self.store.get(job_id) {
                if matches!(job.status, JobStatus::Done | JobStatus::Failed | JobStatus::Cancelled) {
                    return Ok(job);
                }
            }

            // 等待事件
            tokio::select! {
                Ok(event) = receiver.recv() => {
                    if event.job_id() == job_id {
                        if let Some(job) = self.store.get(job_id) {
                            if matches!(job.status, JobStatus::Done | JobStatus::Failed | JobStatus::Cancelled) {
                                return Ok(job);
                            }
                        }
                    }
                }
                _ = tokio::time::sleep(tokio::time::Duration::from_millis(100)) => {
                    // 继续循环
                }
            }
        }
    }

    /// 同步执行 Job (用于需要立即获取结果的场景，如兼容旧 API)
    pub async fn execute_sync(&self, job_type: JobType) -> AppResult<serde_json::Value> {
        let job_id = self.submit(job_type.clone(), JobPriority::Urgent).await?;
        let timeout = job_type.estimated_timeout_secs();
        let job = self.wait_for(&job_id, timeout).await?;
        
        match job.status {
            JobStatus::Done => job.result.ok_or_else(|| 
                crate::error::AppError::Internal("Job completed but no result".to_string())),
            JobStatus::Failed => Err(crate::error::AppError::Internal(
                job.error.unwrap_or_else(|| "Unknown error".to_string()))),
            _ => Err(crate::error::AppError::Internal("Unexpected job status".to_string())),
        }
    }

    /// 获取统计信息
    pub fn stats(&self) -> super::store::JobStoreStats {
        self.store.stats()
    }

    /// 关闭管理器
    pub async fn shutdown(&self) {
        let mut running = self.running.write().await;
        *running = false;
    }
}

// 实现 Clone (共享 Arc)
impl Clone for JobManager {
    fn clone(&self) -> Self {
        Self {
            store: self.store.clone(),
            event_tx: self.event_tx.clone(),
            db: self.db.clone(),
            running: self.running.clone(),
            job_tx: self.job_tx.clone(),
        }
    }
}


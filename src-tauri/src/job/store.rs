//! Job 存储 - 内存中的 Job 状态管理

use std::collections::HashMap;
use std::sync::RwLock;
use super::types::{Job, JobId, JobStatus, JobProgress};

/// Job 存储
pub struct JobStore {
    /// Job 映射表
    jobs: RwLock<HashMap<JobId, Job>>,
    /// 按状态索引 (用于快速查询)
    by_status: RwLock<HashMap<JobStatus, Vec<JobId>>>,
}

impl JobStore {
    /// 创建新的存储
    pub fn new() -> Self {
        Self {
            jobs: RwLock::new(HashMap::new()),
            by_status: RwLock::new(HashMap::new()),
        }
    }

    /// 添加 Job
    pub fn insert(&self, job: Job) {
        let job_id = job.id.clone();
        let status = job.status;
        
        {
            let mut jobs = self.jobs.write().unwrap();
            jobs.insert(job_id.clone(), job);
        }
        
        {
            let mut by_status = self.by_status.write().unwrap();
            by_status.entry(status).or_insert_with(Vec::new).push(job_id);
        }
    }

    /// 获取 Job
    pub fn get(&self, job_id: &JobId) -> Option<Job> {
        let jobs = self.jobs.read().unwrap();
        jobs.get(job_id).cloned()
    }

    /// 更新 Job 状态
    pub fn update_status(&self, job_id: &JobId, old_status: JobStatus, new_status: JobStatus) {
        // 更新 by_status 索引
        {
            let mut by_status = self.by_status.write().unwrap();
            if let Some(ids) = by_status.get_mut(&old_status) {
                ids.retain(|id| id != job_id);
            }
            by_status.entry(new_status).or_insert_with(Vec::new).push(job_id.clone());
        }

        // 更新 job
        {
            let mut jobs = self.jobs.write().unwrap();
            if let Some(job) = jobs.get_mut(job_id) {
                job.status = new_status;
            }
        }
    }

    /// 更新整个 Job
    pub fn update(&self, job: Job) {
        let job_id = job.id.clone();
        let new_status = job.status;
        
        // 获取旧状态
        let old_status = {
            let jobs = self.jobs.read().unwrap();
            jobs.get(&job_id).map(|j| j.status)
        };

        // 如果状态变化，更新索引
        if let Some(old) = old_status {
            if old != new_status {
                let mut by_status = self.by_status.write().unwrap();
                if let Some(ids) = by_status.get_mut(&old) {
                    ids.retain(|id| id != &job_id);
                }
                by_status.entry(new_status).or_insert_with(Vec::new).push(job_id.clone());
            }
        }

        // 更新 job
        {
            let mut jobs = self.jobs.write().unwrap();
            jobs.insert(job_id, job);
        }
    }

    /// 更新 Job 进度
    pub fn update_progress(&self, job_id: &JobId, progress: JobProgress) {
        let mut jobs = self.jobs.write().unwrap();
        if let Some(job) = jobs.get_mut(job_id) {
            job.progress = progress;
        }
    }

    /// 获取指定状态的所有 Job (按优先级排序)
    pub fn get_by_status(&self, status: JobStatus) -> Vec<Job> {
        let by_status = self.by_status.read().unwrap();
        let jobs = self.jobs.read().unwrap();
        
        if let Some(ids) = by_status.get(&status) {
            let mut result: Vec<Job> = ids.iter()
                .filter_map(|id| jobs.get(id).cloned())
                .collect();
            
            // 按优先级降序排序
            result.sort_by(|a, b| b.priority.cmp(&a.priority));
            result
        } else {
            Vec::new()
        }
    }

    /// 获取下一个要执行的 Job (最高优先级的 Queued Job)
    pub fn pop_next_queued(&self) -> Option<Job> {
        let queued = self.get_by_status(JobStatus::Queued);
        queued.into_iter().next()
    }

    /// 获取所有 Job
    pub fn get_all(&self) -> Vec<Job> {
        let jobs = self.jobs.read().unwrap();
        jobs.values().cloned().collect()
    }

    /// 获取 Job 数量
    pub fn len(&self) -> usize {
        let jobs = self.jobs.read().unwrap();
        jobs.len()
    }

    /// 是否为空
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// 清理已完成的 Job (保留最近 N 个)
    pub fn cleanup_completed(&self, keep_count: usize) {
        let mut jobs = self.jobs.write().unwrap();
        let mut by_status = self.by_status.write().unwrap();

        // 收集已完成的 Job
        let mut completed: Vec<(JobId, i64)> = jobs.iter()
            .filter(|(_, j)| matches!(j.status, JobStatus::Done | JobStatus::Failed | JobStatus::Cancelled))
            .map(|(id, j)| (id.clone(), j.completed_at.unwrap_or(0)))
            .collect();

        // 按完成时间排序
        completed.sort_by(|a, b| b.1.cmp(&a.1));

        // 删除超出保留数量的
        if completed.len() > keep_count {
            for (job_id, _) in completed.into_iter().skip(keep_count) {
                if let Some(job) = jobs.remove(&job_id) {
                    if let Some(ids) = by_status.get_mut(&job.status) {
                        ids.retain(|id| id != &job_id);
                    }
                }
            }
        }
    }

    /// 统计信息
    pub fn stats(&self) -> JobStoreStats {
        let by_status = self.by_status.read().unwrap();
        
        JobStoreStats {
            queued: by_status.get(&JobStatus::Queued).map(|v| v.len()).unwrap_or(0),
            running: by_status.get(&JobStatus::Running).map(|v| v.len()).unwrap_or(0),
            done: by_status.get(&JobStatus::Done).map(|v| v.len()).unwrap_or(0),
            failed: by_status.get(&JobStatus::Failed).map(|v| v.len()).unwrap_or(0),
            cancelled: by_status.get(&JobStatus::Cancelled).map(|v| v.len()).unwrap_or(0),
        }
    }
}

impl Default for JobStore {
    fn default() -> Self {
        Self::new()
    }
}

/// 存储统计信息
#[derive(Debug, Clone, serde::Serialize)]
pub struct JobStoreStats {
    pub queued: usize,
    pub running: usize,
    pub done: usize,
    pub failed: usize,
    pub cancelled: usize,
}


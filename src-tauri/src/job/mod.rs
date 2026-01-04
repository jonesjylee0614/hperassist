//! Job 系统模块 - 异步任务管理
//! 
//! 所有耗时超过 50ms 的操作必须通过 Job 系统执行。
//! UI 提交 Job 后立即返回 job_id，通过事件订阅进度。

mod manager;
mod types;
mod executor;
mod store;

pub use manager::JobManager;
pub use types::*;
pub use store::JobStoreStats;


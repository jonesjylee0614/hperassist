//! Effects 层 - 副作用管理
//!
//! 所有 Workspace 写入必须经过 Effects 层：
//! - 可审计：每个 Effect 带 trace_id, source, user_confirmed
//! - 可回滚：保存执行前快照
//! - 可追溯：写入审计日志

pub mod types;
mod manager;

pub use types::*;
pub use manager::*;


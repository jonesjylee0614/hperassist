//! Effects 层 - 副作用管理
//!
//! 所有 Workspace 写入必须经过 Effects 层：
//! - 可审计：每个 Effect 带 trace_id, source, user_confirmed
//! - 可回滚：保存执行前快照
//! - 可追溯：写入审计日志
//!
//! 注意：部分功能尚未完全集成，待后续集成后移除 allow(dead_code)

#![allow(dead_code)]

pub mod types;
mod manager;

pub use types::*;
pub use manager::*;


//! Workspace 真相源模块
//!
//! 提供统一的数据访问层：
//! - WorkspaceState - 单一真相源
//! - 资源适配器 - Task, Entry, Calendar
//!
//! 注意：部分功能尚未完全集成，待后续集成后移除 allow(dead_code)

#![allow(dead_code)]

mod state;
mod adapters;

pub use state::*;
pub use adapters::*;


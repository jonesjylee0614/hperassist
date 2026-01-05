//! Workspace 真相源模块
//!
//! 提供统一的数据访问层：
//! - WorkspaceState - 单一真相源
//! - 资源适配器 - Task, Entry, Calendar

mod state;
mod adapters;

pub use state::*;
pub use adapters::*;


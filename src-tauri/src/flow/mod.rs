//! Flow 管理模块
//!
//! 短期事务状态管理：
//! - FlowState 定义
//! - 生命周期管理（创建、更新、取消、过期）
//! - 槽位收集
//!
//! 注意：部分功能尚未完全集成，待后续集成后移除 allow(dead_code)

#![allow(dead_code)]

mod types;
mod manager;
mod slot_collector;

pub use types::*;
pub use manager::*;
pub use slot_collector::*;


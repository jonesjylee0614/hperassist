//! Flow 管理模块
//!
//! 短期事务状态管理：
//! - FlowState 定义
//! - 生命周期管理（创建、更新、取消、过期）
//! - 槽位收集

mod types;
mod manager;
mod slot_collector;

pub use types::*;
pub use manager::*;
pub use slot_collector::*;


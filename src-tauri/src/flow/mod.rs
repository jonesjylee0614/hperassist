//! Flow 管理模块
//!
//! 短期事务状态管理：
//! - FlowState 定义
//! - 生命周期管理（创建、更新、取消、过期）

mod types;
mod manager;

pub use types::{FlowState, FlowStatus, FlowType};
pub use manager::{FlowManager, FlowManagerConfig};


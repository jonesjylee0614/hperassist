//! 对话状态机模块
//!
//! 提供 AI OS 的核心对话状态管理：
//! - FSM 状态机（6 状态）
//! - Guard 条件
//! - Orchestrator 中控编排
//!
//! 设计文档: docs/CONVERSATION_FSM_DESIGN.md

mod fsm;
mod guard;
mod orchestrator;
pub mod types;

pub use fsm::*;
pub use guard::*;
pub use orchestrator::*;
pub use types::*;


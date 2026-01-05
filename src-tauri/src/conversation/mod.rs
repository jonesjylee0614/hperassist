//! 对话状态机模块
//!
//! 提供 AI OS 的核心对话状态管理：
//! - FSM 状态机（6 状态）
//! - Guard 条件
//! - Orchestrator 中控编排
//!
//! 设计文档: docs/CONVERSATION_FSM_DESIGN.md
//!
//! ## P0-2 语义修复
//!
//! classify_only 方法保证纯读、零副作用，用于 FSM 的 classify_intent API。
//! execute_classified 方法仅在 classify_only 返回 Ready 后调用。

mod fsm;
pub mod guard;
mod orchestrator;
pub mod types;

pub use fsm::*;
pub use guard::*;
pub use orchestrator::{Orchestrator, OrchestratorConfig, OrchestratorState, ClassifyOnlyResult};
pub use types::*;


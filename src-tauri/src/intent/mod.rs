//! 意图识别模块（部分废弃）
//! 
//! ⚠️ IntentParser 已废弃，请使用 SkillRouter
//! 
//! - ✅ IntentRouter: 仍在使用（执行读操作）
//! - ✅ types: 仍在使用（Intent, ExecutionResult 等类型定义）
//! - ❌ IntentParser: 已废弃，使用 SkillRouter 替代

mod router;
mod types;

// IntentParser 已移除，使用 SkillRouter 替代
pub use router::IntentRouter;
pub use types::*;


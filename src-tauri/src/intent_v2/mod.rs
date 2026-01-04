//! 意图识别 V2 模块
//!
//! 带置信度和不确定性表达的意图分类系统：
//! - LLM 意图分类器
//! - 槽位提取器
//! - Prompt 模板管理
//!
//! 注意：部分功能尚未完全集成，待后续集成后移除 allow(dead_code)

#![allow(dead_code)]

mod classifier;
mod slot_extractor;
mod prompt_templates;

pub use classifier::*;
pub use slot_extractor::*;
pub use prompt_templates::*;


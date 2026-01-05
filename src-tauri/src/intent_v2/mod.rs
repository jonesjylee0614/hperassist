//! 意图识别 V2 模块
//!
//! 带置信度和不确定性表达的意图分类系统：
//! - LLM 意图分类器
//! - 槽位提取器
//! - Prompt 模板管理

mod classifier;
mod slot_extractor;
mod prompt_templates;

pub use classifier::IntentClassifierV2;
pub use prompt_templates::SlotExtractPrompt;


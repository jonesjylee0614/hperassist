//! 澄清策略模块
//!
//! 负责生成澄清问题和解析用户回复：
//! - 领域澄清（任务/记录/闲聊）
//! - 槽位澄清（缺失信息补充）
//! - 回复解析
//!
//! 注意：部分功能尚未完全集成，待后续集成后移除 allow(dead_code)

#![allow(dead_code)]

mod question_generator;
mod response_parser;
mod strategy;

pub use question_generator::*;
pub use response_parser::*;
pub use strategy::*;


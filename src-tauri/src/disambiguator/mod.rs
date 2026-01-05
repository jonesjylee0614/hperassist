//! 澄清策略模块
//!
//! 负责生成澄清问题和解析用户回复：
//! - 领域澄清（任务/记录/闲聊）
//! - 槽位澄清（缺失信息补充）
//! - 回复解析

mod question_generator;
mod response_parser;
mod strategy;

pub use question_generator::*;
pub use response_parser::{ParsedResponse, ResponseParser, SimpleParsedResponse};
pub use strategy::*;


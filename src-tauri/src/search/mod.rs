//! 检索模块
//! 
//! 支持 FTS5 全文检索和向量语义检索
//!
//! 注意：部分功能尚未完全集成

#![allow(dead_code)]

pub mod fts;
pub mod vector;
pub mod hybrid;
pub mod ranking;


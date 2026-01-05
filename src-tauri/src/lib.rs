//! HyperAssist 核心库

pub mod commands;
pub mod db;
pub mod crypto;
pub mod security;
pub mod policy;
pub mod search;
pub mod llm;
pub mod ai;
pub mod agent;
pub mod sync;
pub mod blob;
pub mod capture;
pub mod insight;
pub mod schedule;
pub mod error;
pub mod config;
pub mod job;
pub mod intent;
pub mod skill;
pub mod session;
pub mod http_api;

// FSM 新架构模块
pub mod conversation;
pub mod effects;
pub mod intent_v2;
pub mod disambiguator;
pub mod flow;
pub mod workspace;
pub mod trace;
pub mod api;

// planner 模块已废弃，功能已融合到 v2 架构中
// pub mod planner;

// 服务层 - 统一业务抽象
pub mod services;
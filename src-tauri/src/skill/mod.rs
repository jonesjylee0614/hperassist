//! Skill 系统模块
//!
//! 提供统一的能力描述、注册、识别和执行框架
//!
//! ## 模块结构
//!
//! - `types`: 核心类型定义（Skill, SkillCall, SkillResult 等）
//! - `registry`: Skill 注册表（管理、版本控制、缓存）
//! - `router`: Skill 路由器（两阶段路由：检索 + LLM精排）
//! - `validator`: 参数校验器（JSON Schema 校验）
//! - `recognizer`: AI 意图识别器
//! - `executor`: Skill 执行器
//! - `handler`: SkillHandler trait
//! - `handlers`: 内置 Skill Handlers
//! - `trace`: Trace 上下文和审计

pub mod types;
pub mod registry;
pub mod router;
pub mod validator;
pub mod recognizer;
pub mod executor;
pub mod handler;
pub mod handlers;
pub mod trace;

// 重新导出核心类型
pub use registry::SkillRegistry;
pub use router::{SkillRouter, RouteDecision};


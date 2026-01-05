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
//! - `recognizer`: AI 意图识别器（旧版，逐步废弃）
//! - `executor`: Skill 执行器
//! - `handler`: SkillHandler trait（Phase 1 新增）
//! - `handlers`: 内置 Skill Handlers（Phase 1 新增）
//! - `trace`: Trace 上下文和审计
//! - `builtin`: 内置 Skills
//! - `mcp`: MCP 集成
//! - `config`: 配置管理

pub mod types;
pub mod registry;
pub mod router;
pub mod validator;
pub mod recognizer;
pub mod executor;
pub mod handler;
pub mod handlers;
pub mod trace;
pub mod builtin;
pub mod mcp;
pub mod config;

// 重新导出核心类型

pub use registry::SkillRegistry;
pub use router::{SkillRouter, RouteDecision};
pub use handler::{SkillHandler, ExecutionContext, BoxedHandler};


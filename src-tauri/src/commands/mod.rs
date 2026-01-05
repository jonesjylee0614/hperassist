//! 业务命令模块
//!
//! 这些命令模块被 HTTP API (http_api.rs) 和 Tauri invoke 共用。
//! 当前架构：前端统一通过 HTTP API 调用后端，不直接使用 Tauri invoke。
//!
//! 模块说明：
//! - entry: Entry (记录) 的 CRUD 操作
//! - task: Task (任务) 的 CRUD 操作
//! - search: 全文搜索
//! - llm: LLM 对话接口
//! - security: 安全相关（数据库解锁、策略检查）
//! - system: 系统设置
//! - job: 异步 Job 系统
//! - intent: 意图识别和执行 (AI OS)
//! - agent: Agent 工具和模型配置
//! - skill: Skill 系统 (新一代意图识别和执行)
//! - fsm: FSM 状态机 (对话状态管理)

pub mod entry;
pub mod task;
pub mod search;
pub mod llm;
pub mod security;
pub mod system;
pub mod job;
pub mod intent;
pub mod agent;
pub mod skill;
pub mod fsm;


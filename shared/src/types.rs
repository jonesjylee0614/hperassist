//! 共享类型定义

use serde::{Deserialize, Serialize};

/// 安全等级
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum SecurityLevel {
    Public = 0,
    Personal = 1,
    Secret = 2,
    AirGapped = 3,
}

/// Entry 类型
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum EntryType {
    Idea,
    Task,
    Diary,
    Knowledge,
    Emotion,
    Unknown,
}

/// 任务状态
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum TaskStatus {
    Pending,
    InProgress,
    Completed,
    Cancelled,
}

/// 策略动作
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum PolicyAction {
    View,
    SendToLLM,
    Sync,
    Export,
    Share,
    ToolCall,
}

/// 策略决策
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum PolicyDecision {
    Allow,
    Deny,
    Confirm,
    Grant,
}


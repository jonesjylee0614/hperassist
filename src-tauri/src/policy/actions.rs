//! 策略动作定义

use serde::{Deserialize, Serialize};

/// 策略动作类型
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PolicyAction {
    /// 查看
    View,
    /// 发送到云端 LLM
    SendToCloudLLM,
    /// 发送到本地 LLM
    SendToLocalLLM,
    /// 同步
    Sync,
    /// 导出
    Export,
    /// 分享
    Share,
    /// Agent 工具调用
    ToolCall,
}

impl PolicyAction {
    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "view" => Some(Self::View),
            "send_to_llm" | "send_to_cloud_llm" => Some(Self::SendToCloudLLM),
            "send_to_local_llm" => Some(Self::SendToLocalLLM),
            "sync" => Some(Self::Sync),
            "export" => Some(Self::Export),
            "share" => Some(Self::Share),
            "tool_call" => Some(Self::ToolCall),
            _ => None,
        }
    }
}


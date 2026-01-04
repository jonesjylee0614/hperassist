//! 安全等级定义
//! 
//! L0-L3 四级安全模型

use serde::{Deserialize, Serialize};

/// 安全等级
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum SecurityLevel {
    /// L0: 公开信息 - 可以分享到任何地方
    #[serde(rename = "public")]
    Public = 0,
    
    /// L1: 个人信息 - 不宜公开，但可以云端处理
    #[serde(rename = "personal")]  
    Personal = 1,
    
    /// L2: 机密信息 - 仅限本地处理，同步需要加密
    #[serde(rename = "secret")]
    Secret = 2,
    
    /// L3: 绝密信息 - 仅限本地，不同步，不发送给任何云端服务
    #[serde(rename = "airgapped")]
    Airgapped = 3,
}

impl SecurityLevel {
    /// 从数字转换
    pub fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::Public),
            1 => Some(Self::Personal),
            2 => Some(Self::Secret),
            3 => Some(Self::Airgapped),
            _ => None,
        }
    }

    /// 转换为数字
    pub fn as_u8(&self) -> u8 {
        *self as u8
    }

    /// 获取名称
    pub fn name(&self) -> &'static str {
        match self {
            Self::Public => "公开",
            Self::Personal => "个人",
            Self::Secret => "机密",
            Self::Airgapped => "绝密",
        }
    }

    /// 获取代号
    pub fn code(&self) -> &'static str {
        match self {
            Self::Public => "L0",
            Self::Personal => "L1",
            Self::Secret => "L2",
            Self::Airgapped => "L3",
        }
    }

    /// 获取描述
    pub fn description(&self) -> &'static str {
        match self {
            Self::Public => "公开信息，可以分享",
            Self::Personal => "个人信息，可云端处理",
            Self::Secret => "机密信息，仅本地处理",
            Self::Airgapped => "绝密信息，完全隔离",
        }
    }

    /// 是否允许同步到云端
    pub fn allow_sync(&self) -> bool {
        match self {
            Self::Public | Self::Personal | Self::Secret => true,
            Self::Airgapped => false,
        }
    }

    /// 是否允许发送给云端 LLM
    pub fn allow_cloud_llm(&self) -> bool {
        match self {
            Self::Public => true,
            Self::Personal => true, // 但需要脱敏
            Self::Secret | Self::Airgapped => false,
        }
    }

    /// 是否允许发送给本地 LLM
    pub fn allow_local_llm(&self) -> bool {
        true // 本地 LLM 始终允许
    }

    /// 是否允许导出/分享
    pub fn allow_export(&self) -> bool {
        match self {
            Self::Public => true,
            Self::Personal => true, // 需要确认
            Self::Secret | Self::Airgapped => false,
        }
    }

    /// 是否允许 Agent 自动执行
    pub fn allow_agent(&self) -> bool {
        match self {
            Self::Public | Self::Personal => true,
            Self::Secret => true, // 需要确认
            Self::Airgapped => false,
        }
    }

    /// 是否需要用户确认
    pub fn requires_confirmation(&self, action: &str) -> bool {
        match self {
            Self::Public => false,
            Self::Personal => matches!(action, "export" | "share"),
            Self::Secret => matches!(action, "sync" | "export" | "share" | "agent"),
            Self::Airgapped => true, // 任何操作都需要确认
        }
    }

    /// 获取所有等级
    pub fn all() -> [Self; 4] {
        [Self::Public, Self::Personal, Self::Secret, Self::Airgapped]
    }
}

impl Default for SecurityLevel {
    fn default() -> Self {
        Self::Personal
    }
}

impl std::fmt::Display for SecurityLevel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} ({})", self.code(), self.name())
    }
}

impl From<u8> for SecurityLevel {
    fn from(value: u8) -> Self {
        Self::from_u8(value).unwrap_or(Self::Personal)
    }
}

impl From<SecurityLevel> for u8 {
    fn from(level: SecurityLevel) -> Self {
        level.as_u8()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_level_ordering() {
        assert!(SecurityLevel::Public < SecurityLevel::Personal);
        assert!(SecurityLevel::Personal < SecurityLevel::Secret);
        assert!(SecurityLevel::Secret < SecurityLevel::Airgapped);
    }

    #[test]
    fn test_permissions() {
        assert!(SecurityLevel::Public.allow_cloud_llm());
        assert!(!SecurityLevel::Airgapped.allow_cloud_llm());
        assert!(!SecurityLevel::Airgapped.allow_sync());
    }
}

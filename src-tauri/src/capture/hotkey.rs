//! 全局热键

/// 热键管理器
pub struct HotkeyManager;

impl HotkeyManager {
    /// 注册全局热键
    pub fn register(_hotkey: &str, _callback: impl Fn()) {
        // 由 Tauri 插件处理
    }

    /// 注销热键
    pub fn unregister(_hotkey: &str) {
        // 由 Tauri 插件处理
    }
}


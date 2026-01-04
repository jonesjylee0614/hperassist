//! 剪贴板监听
//!
//! 监听剪贴板变化并自动捕获内容

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tokio::sync::mpsc;
use serde::{Deserialize, Serialize};

/// 剪贴板内容类型
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ClipboardContent {
    /// 文本内容
    Text(String),
    /// 图片数据 (PNG bytes)
    Image(Vec<u8>),
    /// HTML 内容
    Html(String),
    /// 文件路径列表
    Files(Vec<String>),
}

/// 剪贴板事件
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClipboardEvent {
    /// 事件 ID
    pub id: String,
    /// 内容
    pub content: ClipboardContent,
    /// 来源应用（如果能获取）
    pub source_app: Option<String>,
    /// 捕获时间
    pub captured_at: i64,
}

/// 剪贴板监听器配置
#[derive(Debug, Clone)]
pub struct ClipboardWatcherConfig {
    /// 轮询间隔（毫秒）
    pub poll_interval_ms: u64,
    /// 是否捕获图片
    pub capture_images: bool,
    /// 最大文本长度
    pub max_text_length: usize,
    /// 是否启用去重
    pub deduplicate: bool,
}

impl Default for ClipboardWatcherConfig {
    fn default() -> Self {
        Self {
            poll_interval_ms: 500,
            capture_images: true,
            max_text_length: 10000,
            deduplicate: true,
        }
    }
}

/// 剪贴板监听器
pub struct ClipboardWatcher {
    config: ClipboardWatcherConfig,
    running: Arc<AtomicBool>,
    last_content_hash: Arc<std::sync::Mutex<Option<u64>>>,
}

impl ClipboardWatcher {
    /// 创建监听器
    pub fn new(config: ClipboardWatcherConfig) -> Self {
        Self {
            config,
            running: Arc::new(AtomicBool::new(false)),
            last_content_hash: Arc::new(std::sync::Mutex::new(None)),
        }
    }

    /// 开始监听，返回事件接收通道
    pub fn start(&self) -> mpsc::Receiver<ClipboardEvent> {
        let (tx, rx) = mpsc::channel(100);
        let running = self.running.clone();
        let config = self.config.clone();
        let last_hash = self.last_content_hash.clone();

        running.store(true, Ordering::SeqCst);

        tokio::spawn(async move {
            Self::watch_loop(running, config, last_hash, tx).await;
        });

        rx
    }

    /// 停止监听
    pub fn stop(&self) {
        self.running.store(false, Ordering::SeqCst);
        tracing::info!("Clipboard watcher stopped");
    }

    /// 是否正在运行
    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    /// 监听循环
    async fn watch_loop(
        running: Arc<AtomicBool>,
        config: ClipboardWatcherConfig,
        last_hash: Arc<std::sync::Mutex<Option<u64>>>,
        tx: mpsc::Sender<ClipboardEvent>,
    ) {
        tracing::info!("Clipboard watcher started");

        while running.load(Ordering::SeqCst) {
            // 尝试读取剪贴板
            if let Some(content) = Self::read_clipboard(&config) {
                // 计算内容哈希
                let hash = Self::content_hash(&content);

                // 检查是否重复
                let is_duplicate = {
                    let mut last = last_hash.lock().unwrap();
                    if config.deduplicate && *last == Some(hash) {
                        true
                    } else {
                        *last = Some(hash);
                        false
                    }
                };

                if !is_duplicate {
                    let event = ClipboardEvent {
                        id: uuid::Uuid::new_v4().to_string(),
                        content,
                        source_app: Self::get_foreground_app(),
                        captured_at: chrono::Utc::now().timestamp(),
                    };

                    if tx.send(event.clone()).await.is_err() {
                        tracing::warn!("Clipboard event channel closed");
                        break;
                    }

                    tracing::debug!("Clipboard content captured: {:?}", event.id);
                }
            }

            tokio::time::sleep(std::time::Duration::from_millis(config.poll_interval_ms)).await;
        }
    }

    /// 读取剪贴板内容
    fn read_clipboard(config: &ClipboardWatcherConfig) -> Option<ClipboardContent> {
        // 使用 arboard crate 读取剪贴板
        // 注意：这里需要在 Cargo.toml 中添加 arboard 依赖
        // 或者使用 Tauri 的剪贴板 API

        // 简化实现：使用 Windows API 或跨平台库
        #[cfg(target_os = "windows")]
        {
            Self::read_clipboard_windows(config)
        }

        #[cfg(not(target_os = "windows"))]
        {
            Self::read_clipboard_generic(config)
        }
    }

    /// Windows 平台剪贴板读取
    #[cfg(target_os = "windows")]
    fn read_clipboard_windows(config: &ClipboardWatcherConfig) -> Option<ClipboardContent> {
        unsafe {
            // 尝试打开剪贴板
            if windows::Win32::System::DataExchange::OpenClipboard(None).is_err() {
                return None;
            }

            let result = Self::read_clipboard_data_windows(config);

            // 关闭剪贴板
            let _ = windows::Win32::System::DataExchange::CloseClipboard();

            result
        }
    }

    #[cfg(target_os = "windows")]
    unsafe fn read_clipboard_data_windows(config: &ClipboardWatcherConfig) -> Option<ClipboardContent> {
        use windows::Win32::System::DataExchange::GetClipboardData;
        use windows::Win32::System::Memory::{GlobalLock, GlobalUnlock};
        use windows::Win32::Foundation::HGLOBAL;

        // CF_UNICODETEXT = 13
        const CF_UNICODETEXT: u32 = 13;

        // 尝试读取 Unicode 文本
        if let Ok(handle) = GetClipboardData(CF_UNICODETEXT) {
            if !handle.0.is_null() {
                // 将 HANDLE 转换为 HGLOBAL
                let hglobal = HGLOBAL(handle.0);
                let ptr = GlobalLock(hglobal);
                if !ptr.is_null() {
                    let text = {
                        let wide_ptr = ptr as *const u16;
                        let mut len = 0;
                        while *wide_ptr.add(len) != 0 {
                            len += 1;
                        }
                        let slice = std::slice::from_raw_parts(wide_ptr, len);
                        String::from_utf16_lossy(slice)
                    };
                    let _ = GlobalUnlock(hglobal);

                    // 截断过长文本
                    let text = if text.len() > config.max_text_length {
                        text[..config.max_text_length].to_string()
                    } else {
                        text
                    };

                    if !text.is_empty() {
                        return Some(ClipboardContent::Text(text));
                    }
                }
            }
        }

        None
    }

    /// 通用剪贴板读取（非 Windows 平台）
    #[cfg(not(target_os = "windows"))]
    fn read_clipboard_generic(_config: &ClipboardWatcherConfig) -> Option<ClipboardContent> {
        // TODO: 使用 arboard 或其他跨平台库
        None
    }

    /// 获取当前前台应用
    fn get_foreground_app() -> Option<String> {
        #[cfg(target_os = "windows")]
        {
            Self::get_foreground_app_windows()
        }

        #[cfg(not(target_os = "windows"))]
        {
            None
        }
    }

    #[cfg(target_os = "windows")]
    fn get_foreground_app_windows() -> Option<String> {
        // TODO: 实现获取前台窗口应用名称
        None
    }

    /// 计算内容哈希
    fn content_hash(content: &ClipboardContent) -> u64 {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};

        let mut hasher = DefaultHasher::new();
        match content {
            ClipboardContent::Text(s) => s.hash(&mut hasher),
            ClipboardContent::Html(s) => s.hash(&mut hasher),
            ClipboardContent::Image(b) => b.hash(&mut hasher),
            ClipboardContent::Files(f) => f.hash(&mut hasher),
        }
        hasher.finish()
    }
}

impl Default for ClipboardWatcher {
    fn default() -> Self {
        Self::new(ClipboardWatcherConfig::default())
    }
}

/// 剪贴板历史记录
pub struct ClipboardHistory {
    items: std::collections::VecDeque<ClipboardEvent>,
    max_items: usize,
}

impl ClipboardHistory {
    pub fn new(max_items: usize) -> Self {
        Self {
            items: std::collections::VecDeque::new(),
            max_items,
        }
    }

    pub fn push(&mut self, event: ClipboardEvent) {
        self.items.push_front(event);
        while self.items.len() > self.max_items {
            self.items.pop_back();
        }
    }

    pub fn get(&self, index: usize) -> Option<&ClipboardEvent> {
        self.items.get(index)
    }

    pub fn search(&self, query: &str) -> Vec<&ClipboardEvent> {
        let query_lower = query.to_lowercase();
        self.items.iter()
            .filter(|e| {
                match &e.content {
                    ClipboardContent::Text(t) => t.to_lowercase().contains(&query_lower),
                    ClipboardContent::Html(h) => h.to_lowercase().contains(&query_lower),
                    _ => false,
                }
            })
            .collect()
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }

    pub fn iter(&self) -> impl Iterator<Item = &ClipboardEvent> {
        self.items.iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_clipboard_history() {
        let mut history = ClipboardHistory::new(3);

        for i in 0..5 {
            history.push(ClipboardEvent {
                id: format!("event-{}", i),
                content: ClipboardContent::Text(format!("Content {}", i)),
                source_app: None,
                captured_at: i as i64,
            });
        }

        assert_eq!(history.len(), 3);
        assert_eq!(history.get(0).unwrap().id, "event-4");
        assert_eq!(history.get(2).unwrap().id, "event-2");
    }

    #[test]
    fn test_content_hash() {
        let content1 = ClipboardContent::Text("hello".to_string());
        let content2 = ClipboardContent::Text("hello".to_string());
        let content3 = ClipboardContent::Text("world".to_string());

        assert_eq!(
            ClipboardWatcher::content_hash(&content1),
            ClipboardWatcher::content_hash(&content2)
        );
        assert_ne!(
            ClipboardWatcher::content_hash(&content1),
            ClipboardWatcher::content_hash(&content3)
        );
    }
}

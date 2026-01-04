//! 上下文裁剪

/// 上下文管理器
pub struct ContextManager;

impl ContextManager {
    /// 裁剪上下文到指定 token 数
    pub fn truncate(content: &str, max_tokens: usize) -> String {
        // 粗略估计：1 token ≈ 4 字符
        let max_chars = max_tokens * 4;
        if content.len() <= max_chars {
            content.to_string()
        } else {
            format!("{}...[已截断]", &content[..max_chars])
        }
    }

    /// 提取关键句子
    pub fn extract_key_sentences(content: &str, max_sentences: usize) -> Vec<String> {
        content
            .split(|c| c == '。' || c == '.' || c == '！' || c == '?' || c == '？')
            .filter(|s| !s.trim().is_empty())
            .take(max_sentences)
            .map(|s| s.trim().to_string())
            .collect()
    }
}


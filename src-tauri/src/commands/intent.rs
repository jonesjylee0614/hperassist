//! 意图相关命令
//! 
//! ⚠️ 这些命令是 Tauri 原生调用，但我们已统一使用 HTTP API。
//! 保留这些命令是为了向后兼容，建议使用 /api/ai/chat/v2 端点。

use crate::error::AppResult;
use crate::intent::{IntentRouter, IntentResult, ExecutionResult, Intent};
use crate::db::Database;
use tauri::State;

/// 解析用户输入意图（向后兼容）
/// 
/// 建议使用 HTTP API: POST /api/ai/chat/v2
#[tauri::command]
pub async fn parse_intent(
    input: String,
    _use_llm: Option<bool>,
) -> AppResult<IntentResult> {
    // 简化实现：直接返回对话意图
    // 完整的意图识别请使用 /api/ai/chat/v2
    Ok(IntentResult {
        intent: Intent::Conversation { message: input.clone() },
        confidence: 0.5,
        raw_input: input,
        suggested_response: Some("请使用 /api/ai/chat/v2 端点获取完整功能".to_string()),
    })
}

/// 执行意图
#[tauri::command]
pub async fn execute_intent(
    intent_result: IntentResult,
    db: State<'_, Database>,
) -> AppResult<ExecutionResult> {
    let router = IntentRouter::new();
    router.execute(&intent_result.intent, Some(&db)).await
}

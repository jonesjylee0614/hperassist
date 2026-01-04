//! 意图相关命令

use crate::error::AppResult;
use crate::intent::{IntentParser, IntentRouter, IntentResult, ExecutionResult};
use crate::db::Database;
use tauri::State;

/// 解析用户输入意图
#[tauri::command]
pub async fn parse_intent(
    input: String,
    use_llm: Option<bool>,
) -> AppResult<IntentResult> {
    let parser = IntentParser::new(use_llm.unwrap_or(true));
    parser.parse(&input).await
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


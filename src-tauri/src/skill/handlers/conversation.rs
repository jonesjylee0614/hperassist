//! 闲聊对话 Handler

use crate::intent::ExecutionResult;
use crate::skill::handler::{ExecutionContext, ExecuteFuture, SkillHandler};

/// 闲聊对话 Handler
pub struct ConversationHandler;

impl SkillHandler for ConversationHandler {
    fn skill_id(&self) -> &str {
        "builtin.conversation"
    }

    fn execute<'a>(
        &'a self,
        _ctx: &'a ExecutionContext,
        arguments: &'a serde_json::Value,
    ) -> ExecuteFuture<'a> {
        Box::pin(async move {
            let message = arguments
                .get("message")
                .and_then(|v| v.as_str())
                .unwrap_or("你好");
            
            // 根据输入生成友好的对话回复
            let response = generate_response(message);
            
            Ok(ExecutionResult {
                success: true,
                message: response,
                data: Some(serde_json::json!({
                    "type": "conversation",
                    "input": message,
                })),
                suggestions: vec![
                    "查看我的任务".to_string(),
                    "记录一个想法".to_string(),
                ],
            })
        })
    }
}

fn generate_response(input: &str) -> String {
    let input_lower = input.to_lowercase();
    
    // 匹配常见的打招呼
    if input_lower.contains("你好") || input_lower.contains("hi") || input_lower.contains("hello") {
        return "👋 你好！我是你的智能助手。有什么我可以帮你的吗？\n\n试试说「查看我的任务」或「记录一个想法」。".to_string();
    }
    
    if input_lower.contains("谢谢") || input_lower.contains("thanks") {
        return "😊 不客气！有需要随时叫我。".to_string();
    }
    
    if input_lower.contains("再见") || input_lower.contains("bye") {
        return "👋 再见！有需要随时回来找我。".to_string();
    }
    
    if input_lower.contains("你是谁") || input_lower.contains("介绍") {
        return "我是 HyperAssist 智能助手 🤖\n\n我可以帮你：\n• 记录想法和笔记\n• 管理任务\n• 搜索你的内容\n\n用自然语言和我交流就行！".to_string();
    }
    
    if input_lower.contains("能做什么") || input_lower.contains("功能") {
        return "我的主要功能：\n\n📝 **记录** - 「记录 今天学了新东西」\n✅ **任务** - 「创建任务 完成报告」\n🔍 **搜索** - 「搜索 会议内容」\n\n直接说你想做的事情就可以！".to_string();
    }
    
    // 默认回复
    format!(
        "我理解你说的是「{}」，不过我可能还不太明白你的意思。\n\n🤔 你可以尝试：\n• 「创建任务 xxx」创建任务\n• 「记录 xxx」保存笔记\n• 「搜索 xxx」查找内容\n• 「帮助」获取更多指引",
        input
    )
}

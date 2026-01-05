//! 帮助 Handler

use crate::intent::ExecutionResult;
use crate::skill::handler::{ExecutionContext, ExecuteFuture, SkillHandler};

/// 帮助 Handler
pub struct HelpHandler;

impl SkillHandler for HelpHandler {
    fn skill_id(&self) -> &str {
        "builtin.help"
    }

    fn execute<'a>(
        &'a self,
        _ctx: &'a ExecutionContext,
        arguments: &'a serde_json::Value,
    ) -> ExecuteFuture<'a> {
        Box::pin(async move {
            let topic = arguments.get("topic").and_then(|v| v.as_str());
            
            let help_text = match topic {
                Some("task") | Some("任务") => {
                    r#"✅ **任务管理帮助**

我可以帮你管理任务：

• "创建任务 [内容]" - 创建新任务
• "查看我的任务" - 列出所有任务
• "完成任务 [序号]" - 完成指定任务

示例：
- "创建任务 完成项目文档"
- "有什么任务要做"
- "完成第1个任务""#
                }
                Some("search") | Some("搜索") => {
                    r#"🔍 **搜索帮助**

我可以帮你在记录中搜索：

• "搜索 [关键词]" - 搜索包含关键词的记录
• "找一下关于xxx的" - 搜索相关内容

示例：
- "搜索会议记录"
- "找一下关于项目的笔记""#
                }
                Some("entry") | Some("记录") => {
                    r#"📝 **记录帮助**

我可以帮你记录各种内容：

• "记录 [内容]" - 快速记录
• "想法：[内容]" - 记录想法
• "日记：[内容]" - 写日记

示例：
- "记录：今天学了新技术"
- "想法：优化用户体验""#
                }
                _ => {
                    r#"👋 **HyperAssist 帮助**

我是你的智能个人助手，可以帮你：

📝 **记录**
• "记录 [内容]" - 快速记录想法
• "查看我的记录" - 浏览记录

✅ **任务**
• "创建任务 [内容]" - 创建新任务
• "查看我的任务" - 列出任务

🔍 **搜索**
• "搜索 [关键词]" - 搜索记录

💡 **提示**
只需用自然语言和我交流，不需要记住命令！

输入 "帮助 任务" 或 "帮助 记录" 了解更多。"#
                }
            };
            
            Ok(ExecutionResult {
                success: true,
                message: help_text.to_string(),
                data: Some(serde_json::json!({
                    "type": "help",
                    "topic": topic,
                })),
                suggestions: vec![
                    "记录一个想法".to_string(),
                    "查看我的任务".to_string(),
                ],
            })
        })
    }
}

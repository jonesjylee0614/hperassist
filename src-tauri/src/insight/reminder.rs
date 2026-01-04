//! 智能提醒
//!
//! 基于上下文和模式生成智能提醒

use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use chrono::Timelike;
use crate::db::models::entry::Entry;
use super::pattern::{Pattern, PatternType};

/// 提醒
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Reminder {
    /// 提醒 ID
    pub id: String,
    /// 提醒类型
    pub reminder_type: ReminderType,
    /// 提醒标题
    pub title: String,
    /// 提醒内容
    pub message: String,
    /// 优先级 (1-5, 5最高)
    pub priority: u8,
    /// 触发时间
    pub trigger_at: Option<i64>,
    /// 关联的条目 ID
    pub related_entry_id: Option<String>,
    /// 创建时间
    pub created_at: i64,
    /// 是否已读
    pub is_read: bool,
    /// 是否已处理
    pub is_handled: bool,
}

/// 提醒类型
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReminderType {
    /// 任务截止提醒
    TaskDue,
    /// 习惯提醒
    HabitReminder,
    /// 模式洞察
    PatternInsight,
    /// 每日回顾
    DailyReview,
    /// 每周总结
    WeeklyReview,
    /// 自定义提醒
    Custom,
}

/// 提醒生成器
pub struct ReminderGenerator {
    /// 生成的提醒队列
    reminders: VecDeque<Reminder>,
}

impl ReminderGenerator {
    pub fn new() -> Self {
        Self {
            reminders: VecDeque::new(),
        }
    }

    /// 根据条目和模式生成提醒
    pub fn generate(
        &mut self,
        entries: &[Entry],
        patterns: &[Pattern],
    ) -> Vec<Reminder> {
        let mut new_reminders = Vec::new();
        let now = chrono::Utc::now().timestamp();

        // 1. 任务截止提醒
        new_reminders.extend(self.generate_task_reminders(entries, now));

        // 2. 基于模式的洞察提醒
        new_reminders.extend(self.generate_pattern_reminders(patterns, now));

        // 3. 每日回顾提醒
        if let Some(r) = self.generate_daily_review_reminder(entries, now) {
            new_reminders.push(r);
        }

        // 去重并排序
        new_reminders.sort_by_key(|r| std::cmp::Reverse(r.priority));
        new_reminders
    }

    /// 生成任务相关提醒
    fn generate_task_reminders(&self, entries: &[Entry], now: i64) -> Vec<Reminder> {
        let mut reminders = Vec::new();

        let tasks: Vec<_> = entries.iter()
            .filter(|e| e.entry_type == "task" && e.status == "active")
            .collect();

        // 检查长期未完成的任务
        let one_week_ago = now - 7 * 24 * 3600;
        for task in tasks.iter().filter(|t| t.created_at < one_week_ago) {
            reminders.push(Reminder {
                id: uuid::Uuid::new_v4().to_string(),
                reminder_type: ReminderType::TaskDue,
                title: "任务滞留提醒".to_string(),
                message: format!("任务「{}」已创建超过一周，是否需要处理？", 
                    Self::truncate_content(&task.content, 20)),
                priority: 3,
                trigger_at: Some(now),
                related_entry_id: Some(task.id.clone()),
                created_at: now,
                is_read: false,
                is_handled: false,
            });
        }

        // 如果有很多未完成任务，提醒用户
        if tasks.len() >= 10 {
            reminders.push(Reminder {
                id: uuid::Uuid::new_v4().to_string(),
                reminder_type: ReminderType::TaskDue,
                title: "任务积压提醒".to_string(),
                message: format!("你有 {} 个待处理任务，建议整理一下", tasks.len()),
                priority: 4,
                trigger_at: Some(now),
                related_entry_id: None,
                created_at: now,
                is_read: false,
                is_handled: false,
            });
        }

        reminders
    }

    /// 根据模式生成提醒
    fn generate_pattern_reminders(&self, patterns: &[Pattern], now: i64) -> Vec<Reminder> {
        let mut reminders = Vec::new();

        for pattern in patterns {
            // 只对高置信度的模式生成提醒
            if pattern.confidence < 0.5 {
                continue;
            }

            let (priority, title) = match pattern.pattern_type {
                PatternType::Procrastination => (4, "拖延提醒"),
                PatternType::TimeHabit => (2, "习惯洞察"),
                PatternType::TopicFocus => (2, "主题发现"),
                PatternType::ProductivityPeak => (2, "效率洞察"),
                PatternType::CompletionRate => (3, "完成率分析"),
                _ => continue,
            };

            let mut message = pattern.description.clone();
            if let Some(action) = &pattern.suggested_action {
                message.push_str(&format!("\n建议：{}", action));
            }

            reminders.push(Reminder {
                id: uuid::Uuid::new_v4().to_string(),
                reminder_type: ReminderType::PatternInsight,
                title: title.to_string(),
                message,
                priority,
                trigger_at: Some(now),
                related_entry_id: pattern.evidence.first().cloned(),
                created_at: now,
                is_read: false,
                is_handled: false,
            });
        }

        reminders
    }

    /// 生成每日回顾提醒
    fn generate_daily_review_reminder(&self, entries: &[Entry], now: i64) -> Option<Reminder> {
        // 检查是否是晚上 8-10 点
        let dt = chrono::DateTime::from_timestamp(now, 0)?;
        let hour = dt.hour();

        if hour < 20 || hour >= 22 {
            return None;
        }

        // 统计今日条目
        let today_start = now - now % (24 * 3600);
        let today_entries: Vec<_> = entries.iter()
            .filter(|e| e.created_at >= today_start)
            .collect();

        if today_entries.is_empty() {
            return Some(Reminder {
                id: uuid::Uuid::new_v4().to_string(),
                reminder_type: ReminderType::DailyReview,
                title: "每日回顾".to_string(),
                message: "今天还没有记录，花点时间回顾一下今天吧".to_string(),
                priority: 2,
                trigger_at: Some(now),
                related_entry_id: None,
                created_at: now,
                is_read: false,
                is_handled: false,
            });
        }

        let completed_tasks = today_entries.iter()
            .filter(|e| e.entry_type == "task" && e.status == "completed")
            .count();

        Some(Reminder {
            id: uuid::Uuid::new_v4().to_string(),
            reminder_type: ReminderType::DailyReview,
            title: "每日回顾".to_string(),
            message: format!(
                "今天记录了 {} 条内容，完成了 {} 个任务",
                today_entries.len(),
                completed_tasks
            ),
            priority: 2,
            trigger_at: Some(now),
            related_entry_id: None,
            created_at: now,
            is_read: false,
            is_handled: false,
        })
    }

    /// 截断内容
    fn truncate_content(content: &str, max_len: usize) -> String {
        if content.chars().count() <= max_len {
            content.to_string()
        } else {
            let truncated: String = content.chars().take(max_len).collect();
            format!("{}...", truncated)
        }
    }

    /// 标记提醒为已读
    pub fn mark_as_read(&mut self, reminder_id: &str) {
        for r in &mut self.reminders {
            if r.id == reminder_id {
                r.is_read = true;
                break;
            }
        }
    }

    /// 标记提醒为已处理
    pub fn mark_as_handled(&mut self, reminder_id: &str) {
        for r in &mut self.reminders {
            if r.id == reminder_id {
                r.is_handled = true;
                break;
            }
        }
    }

    /// 获取未读提醒
    pub fn get_unread(&self) -> Vec<&Reminder> {
        self.reminders.iter()
            .filter(|r| !r.is_read)
            .collect()
    }

    /// 清理已处理的提醒
    pub fn cleanup(&mut self) {
        self.reminders.retain(|r| !r.is_handled);
    }
}

impl Default for ReminderGenerator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_truncate_content() {
        assert_eq!(ReminderGenerator::truncate_content("短内容", 10), "短内容");
        assert_eq!(ReminderGenerator::truncate_content("这是一段很长的内容", 5), "这是一段很...");
    }
}

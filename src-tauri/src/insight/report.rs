//! 报告生成
//!
//! 生成各类分析报告

use serde::{Deserialize, Serialize};
use chrono::Timelike;
use crate::db::models::entry::Entry;
use super::pattern::{Pattern, PatternRecognizer};

/// 报告
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Report {
    /// 报告 ID
    pub id: String,
    /// 报告类型
    pub report_type: ReportType,
    /// 报告标题
    pub title: String,
    /// 报告周期
    pub period: ReportPeriod,
    /// 摘要
    pub summary: String,
    /// 统计数据
    pub stats: ReportStats,
    /// 识别到的模式
    pub patterns: Vec<Pattern>,
    /// 详细内容（Markdown 格式）
    pub content: String,
    /// 生成时间
    pub generated_at: i64,
}

/// 报告类型
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReportType {
    /// 每日报告
    Daily,
    /// 每周报告
    Weekly,
    /// 每月报告
    Monthly,
    /// 自定义报告
    Custom,
}

/// 报告周期
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReportPeriod {
    /// 开始时间
    pub start: i64,
    /// 结束时间
    pub end: i64,
}

/// 报告统计
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ReportStats {
    /// 总条目数
    pub total_entries: usize,
    /// 各类型条目数
    pub entries_by_type: std::collections::HashMap<String, usize>,
    /// 任务完成数
    pub tasks_completed: usize,
    /// 任务总数
    pub tasks_total: usize,
    /// 任务完成率
    pub completion_rate: f64,
    /// 最活跃时间
    pub peak_hour: Option<u32>,
    /// 平均每日条目数
    pub avg_entries_per_day: f64,
}

/// 报告生成器
pub struct ReportGenerator {
    pattern_recognizer: PatternRecognizer,
}

impl ReportGenerator {
    pub fn new() -> Self {
        Self {
            pattern_recognizer: PatternRecognizer::new(30),
        }
    }

    /// 生成每日报告
    pub fn daily_report(&self, entries: &[Entry], date: i64) -> Report {
        let start = date - date % (24 * 3600);
        let end = start + 24 * 3600 - 1;
        
        let period_entries: Vec<_> = entries.iter()
            .filter(|e| e.created_at >= start && e.created_at <= end)
            .cloned()
            .collect();

        let stats = self.calculate_stats(&period_entries);
        let patterns = self.pattern_recognizer.analyze(&period_entries);

        let dt = chrono::DateTime::from_timestamp(date, 0)
            .unwrap_or_else(|| chrono::Utc::now());
        let date_str = dt.format("%Y年%m月%d日").to_string();

        let summary = self.generate_daily_summary(&stats, &patterns);
        let content = self.generate_daily_content(&period_entries, &stats, &patterns, &date_str);

        Report {
            id: uuid::Uuid::new_v4().to_string(),
            report_type: ReportType::Daily,
            title: format!("{} 日报", date_str),
            period: ReportPeriod { start, end },
            summary,
            stats,
            patterns,
            content,
            generated_at: chrono::Utc::now().timestamp(),
        }
    }

    /// 生成每周报告
    pub fn weekly_report(&self, entries: &[Entry], week_start: i64) -> Report {
        let start = week_start - week_start % (24 * 3600);
        let end = start + 7 * 24 * 3600 - 1;

        let period_entries: Vec<_> = entries.iter()
            .filter(|e| e.created_at >= start && e.created_at <= end)
            .cloned()
            .collect();

        let stats = self.calculate_stats(&period_entries);
        let patterns = self.pattern_recognizer.analyze(&period_entries);

        let start_dt = chrono::DateTime::from_timestamp(start, 0)
            .unwrap_or_else(|| chrono::Utc::now());
        let end_dt = chrono::DateTime::from_timestamp(end, 0)
            .unwrap_or_else(|| chrono::Utc::now());
        
        let period_str = format!(
            "{} - {}",
            start_dt.format("%m月%d日"),
            end_dt.format("%m月%d日")
        );

        let summary = self.generate_weekly_summary(&stats, &patterns);
        let content = self.generate_weekly_content(&period_entries, &stats, &patterns, &period_str);

        Report {
            id: uuid::Uuid::new_v4().to_string(),
            report_type: ReportType::Weekly,
            title: format!("周报 ({})", period_str),
            period: ReportPeriod { start, end },
            summary,
            stats,
            patterns,
            content,
            generated_at: chrono::Utc::now().timestamp(),
        }
    }

    /// 计算统计数据
    fn calculate_stats(&self, entries: &[Entry]) -> ReportStats {
        let mut stats = ReportStats {
            total_entries: entries.len(),
            ..Default::default()
        };

        // 按类型统计
        for entry in entries {
            *stats.entries_by_type.entry(entry.entry_type.clone()).or_insert(0) += 1;
            
            if entry.entry_type == "task" {
                stats.tasks_total += 1;
                if entry.status == "completed" {
                    stats.tasks_completed += 1;
                }
            }
        }

        // 计算完成率
        if stats.tasks_total > 0 {
            stats.completion_rate = stats.tasks_completed as f64 / stats.tasks_total as f64;
        }

        // 计算高峰时段
        let mut hour_counts = [0u32; 24];
        for entry in entries {
            if let Some(dt) = chrono::DateTime::from_timestamp(entry.created_at, 0) {
                hour_counts[dt.hour() as usize] += 1;
            }
        }
        stats.peak_hour = hour_counts.iter()
            .enumerate()
            .max_by_key(|(_, &count)| count)
            .filter(|(_, &count)| count > 0)
            .map(|(hour, _)| hour as u32);

        stats
    }

    /// 生成每日摘要
    fn generate_daily_summary(&self, stats: &ReportStats, patterns: &[Pattern]) -> String {
        let mut summary_parts = Vec::new();

        summary_parts.push(format!("今日记录 {} 条", stats.total_entries));

        if stats.tasks_total > 0 {
            summary_parts.push(format!(
                "完成 {}/{} 个任务 ({}%)",
                stats.tasks_completed,
                stats.tasks_total,
                (stats.completion_rate * 100.0) as u32
            ));
        }

        if !patterns.is_empty() {
            summary_parts.push(format!("发现 {} 个行为模式", patterns.len()));
        }

        summary_parts.join("，")
    }

    /// 生成每周摘要
    fn generate_weekly_summary(&self, stats: &ReportStats, _patterns: &[Pattern]) -> String {
        let mut summary_parts = Vec::new();

        let days = 7.0;
        let avg = stats.total_entries as f64 / days;
        summary_parts.push(format!("本周记录 {} 条，日均 {:.1} 条", stats.total_entries, avg));

        if stats.tasks_total > 0 {
            summary_parts.push(format!(
                "任务完成率 {}%",
                (stats.completion_rate * 100.0) as u32
            ));
        }

        if let Some(hour) = stats.peak_hour {
            summary_parts.push(format!("高峰时段 {}:00", hour));
        }

        summary_parts.join("，")
    }

    /// 生成每日详细内容
    fn generate_daily_content(
        &self,
        entries: &[Entry],
        stats: &ReportStats,
        patterns: &[Pattern],
        date_str: &str,
    ) -> String {
        let mut content = String::new();

        content.push_str(&format!("# {} 日报\n\n", date_str));

        // 概览
        content.push_str("## 📊 概览\n\n");
        content.push_str(&format!("- 总记录数: **{}** 条\n", stats.total_entries));
        
        for (entry_type, count) in &stats.entries_by_type {
            let emoji = match entry_type.as_str() {
                "task" => "✅",
                "diary" => "📝",
                "idea" => "💡",
                "knowledge" => "📚",
                _ => "📌",
            };
            content.push_str(&format!("- {} {}: {} 条\n", emoji, entry_type, count));
        }

        if stats.tasks_total > 0 {
            content.push_str(&format!(
                "- 任务完成率: **{}%** ({}/{})\n",
                (stats.completion_rate * 100.0) as u32,
                stats.tasks_completed,
                stats.tasks_total
            ));
        }

        content.push_str("\n");

        // 模式洞察
        if !patterns.is_empty() {
            content.push_str("## 🔍 洞察\n\n");
            for pattern in patterns {
                content.push_str(&format!("- **{}**: {}\n", 
                    self.pattern_type_emoji(pattern.pattern_type),
                    pattern.description
                ));
                if let Some(action) = &pattern.suggested_action {
                    content.push_str(&format!("  - 建议: {}\n", action));
                }
            }
            content.push_str("\n");
        }

        // 今日记录
        if !entries.is_empty() {
            content.push_str("## 📝 今日记录\n\n");
            for entry in entries.iter().take(10) {
                let preview: String = entry.content.chars().take(50).collect();
                let suffix = if entry.content.chars().count() > 50 { "..." } else { "" };
                content.push_str(&format!("- {}{}\n", preview, suffix));
            }
            if entries.len() > 10 {
                content.push_str(&format!("\n*...还有 {} 条记录*\n", entries.len() - 10));
            }
        }

        content
    }

    /// 生成每周详细内容
    fn generate_weekly_content(
        &self,
        _entries: &[Entry],
        stats: &ReportStats,
        patterns: &[Pattern],
        period_str: &str,
    ) -> String {
        let mut content = String::new();

        content.push_str(&format!("# 周报 ({})\n\n", period_str));

        // 概览
        content.push_str("## 📊 本周概览\n\n");
        content.push_str(&format!("- 总记录数: **{}** 条\n", stats.total_entries));
        content.push_str(&format!("- 日均记录: **{:.1}** 条\n", stats.total_entries as f64 / 7.0));

        if stats.tasks_total > 0 {
            content.push_str(&format!(
                "- 任务完成率: **{}%** ({}/{})\n",
                (stats.completion_rate * 100.0) as u32,
                stats.tasks_completed,
                stats.tasks_total
            ));
        }

        if let Some(hour) = stats.peak_hour {
            content.push_str(&format!("- 高产时段: **{}:00**\n", hour));
        }

        content.push_str("\n");

        // 类型分布
        if !stats.entries_by_type.is_empty() {
            content.push_str("## 📈 类型分布\n\n");
            content.push_str("| 类型 | 数量 | 占比 |\n");
            content.push_str("|------|------|------|\n");
            for (entry_type, count) in &stats.entries_by_type {
                let percentage = *count as f64 / stats.total_entries as f64 * 100.0;
                content.push_str(&format!("| {} | {} | {:.1}% |\n", entry_type, count, percentage));
            }
            content.push_str("\n");
        }

        // 模式洞察
        if !patterns.is_empty() {
            content.push_str("## 🔍 本周洞察\n\n");
            for pattern in patterns {
                content.push_str(&format!("### {} {}\n\n", 
                    self.pattern_type_emoji(pattern.pattern_type),
                    pattern.description
                ));
                content.push_str(&format!("置信度: {:.0}%\n\n", pattern.confidence * 100.0));
                if let Some(action) = &pattern.suggested_action {
                    content.push_str(&format!("> 💡 建议: {}\n\n", action));
                }
            }
        }

        // 建议
        content.push_str("## 💡 下周建议\n\n");
        if stats.completion_rate < 0.5 && stats.tasks_total > 0 {
            content.push_str("- 尝试减少任务数量，聚焦重要事项\n");
        }
        if stats.total_entries < 7 {
            content.push_str("- 保持每日记录习惯，捕捉更多想法\n");
        }
        if let Some(hour) = stats.peak_hour {
            content.push_str(&format!("- 在 {}:00 前后安排重要任务\n", hour));
        }

        content
    }

    fn pattern_type_emoji(&self, pattern_type: super::pattern::PatternType) -> &'static str {
        match pattern_type {
            super::pattern::PatternType::TimeHabit => "⏰",
            super::pattern::PatternType::TopicFocus => "🎯",
            super::pattern::PatternType::Procrastination => "⚠️",
            super::pattern::PatternType::MoodFluctuation => "🎭",
            super::pattern::PatternType::ProductivityPeak => "📈",
            super::pattern::PatternType::CompletionRate => "✅",
            super::pattern::PatternType::KnowledgeLink => "🔗",
        }
    }
}

impl Default for ReportGenerator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_entry(entry_type: &str, status: &str, created_at: i64) -> Entry {
        Entry {
            id: uuid::Uuid::new_v4().to_string(),
            content: format!("Test {} content", entry_type),
            security_level: 1,
            entry_type: entry_type.to_string(),
            status: status.to_string(),
            created_at,
            updated_at: created_at,
            deleted_at: None,
            version: 1,
        }
    }

    #[test]
    fn test_calculate_stats() {
        let generator = ReportGenerator::new();
        let now = chrono::Utc::now().timestamp();

        let entries = vec![
            make_entry("task", "completed", now),
            make_entry("task", "active", now),
            make_entry("diary", "active", now),
            make_entry("idea", "active", now),
        ];

        let stats = generator.calculate_stats(&entries);
        
        assert_eq!(stats.total_entries, 4);
        assert_eq!(stats.tasks_total, 2);
        assert_eq!(stats.tasks_completed, 1);
        assert_eq!(stats.completion_rate, 0.5);
    }
}

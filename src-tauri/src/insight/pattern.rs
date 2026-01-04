//! 模式识别
//!
//! 从用户行为数据中识别模式和规律

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use chrono::{Datelike, Timelike};
use crate::db::models::entry::Entry;

/// 识别到的模式
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Pattern {
    /// 模式 ID
    pub id: String,
    /// 模式类型
    pub pattern_type: PatternType,
    /// 模式描述
    pub description: String,
    /// 置信度 (0.0 - 1.0)
    pub confidence: f64,
    /// 支撑数据（条目ID列表）
    pub evidence: Vec<String>,
    /// 建议的行动
    pub suggested_action: Option<String>,
    /// 识别时间
    pub detected_at: i64,
}

/// 模式类型
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PatternType {
    /// 时间规律（如：每天早上记录日记）
    TimeHabit,
    /// 主题聚焦（如：最近关注某个话题）
    TopicFocus,
    /// 拖延行为
    Procrastination,
    /// 情绪波动
    MoodFluctuation,
    /// 生产力高峰
    ProductivityPeak,
    /// 任务完成率变化
    CompletionRate,
    /// 知识关联
    KnowledgeLink,
}

/// 时间段统计
#[derive(Debug, Clone, Default)]
pub struct TimeSlotStats {
    pub hour_counts: [u32; 24],
    pub weekday_counts: [u32; 7],
}

impl TimeSlotStats {
    pub fn add(&mut self, timestamp: i64) {
        let dt = chrono::DateTime::from_timestamp(timestamp, 0)
            .unwrap_or_else(|| chrono::Utc::now());
        
        let hour = dt.hour() as usize;
        let weekday = dt.weekday().num_days_from_monday() as usize;
        
        self.hour_counts[hour] += 1;
        self.weekday_counts[weekday] += 1;
    }

    pub fn peak_hour(&self) -> usize {
        self.hour_counts.iter()
            .enumerate()
            .max_by_key(|(_, &count)| count)
            .map(|(hour, _)| hour)
            .unwrap_or(9)
    }

    pub fn peak_weekday(&self) -> usize {
        self.weekday_counts.iter()
            .enumerate()
            .max_by_key(|(_, &count)| count)
            .map(|(day, _)| day)
            .unwrap_or(0)
    }
}

/// 模式识别器
pub struct PatternRecognizer {
    /// 分析时间范围（天数）
    analysis_days: u32,
}

impl PatternRecognizer {
    pub fn new(analysis_days: u32) -> Self {
        Self { analysis_days }
    }

    /// 分析条目，识别所有模式
    pub fn analyze(&self, entries: &[Entry]) -> Vec<Pattern> {
        let mut patterns = Vec::new();
        let _now = chrono::Utc::now().timestamp();

        // 1. 时间习惯分析
        if let Some(pattern) = self.detect_time_habits(entries) {
            patterns.push(pattern);
        }

        // 2. 主题聚焦分析
        patterns.extend(self.detect_topic_focus(entries));

        // 3. 拖延行为检测
        if let Some(pattern) = self.detect_procrastination(entries) {
            patterns.push(pattern);
        }

        // 4. 生产力分析
        if let Some(pattern) = self.detect_productivity_patterns(entries) {
            patterns.push(pattern);
        }

        // 5. 任务完成率分析
        if let Some(pattern) = self.detect_completion_rate(entries) {
            patterns.push(pattern);
        }

        patterns
    }

    /// 检测时间习惯
    fn detect_time_habits(&self, entries: &[Entry]) -> Option<Pattern> {
        if entries.len() < 7 {
            return None;
        }

        let mut stats = TimeSlotStats::default();
        for entry in entries {
            stats.add(entry.created_at);
        }

        let peak_hour = stats.peak_hour();
        let peak_count = stats.hour_counts[peak_hour];
        let total_count: u32 = stats.hour_counts.iter().sum();

        // 如果某个时间段占比超过 20%，认为是习惯
        let concentration = peak_count as f64 / total_count as f64;
        if concentration > 0.2 && peak_count >= 5 {
            let time_str = format!("{}:00", peak_hour);
            return Some(Pattern {
                id: uuid::Uuid::new_v4().to_string(),
                pattern_type: PatternType::TimeHabit,
                description: format!("你经常在 {} 左右进行记录", time_str),
                confidence: concentration.min(1.0),
                evidence: entries.iter()
                    .filter(|e| {
                        chrono::DateTime::from_timestamp(e.created_at, 0)
                            .map(|dt| dt.hour() as usize == peak_hour)
                            .unwrap_or(false)
                    })
                    .take(5)
                    .map(|e| e.id.clone())
                    .collect(),
                suggested_action: Some(format!("建议在 {} 设置每日回顾提醒", time_str)),
                detected_at: chrono::Utc::now().timestamp(),
            });
        }

        None
    }

    /// 检测主题聚焦
    fn detect_topic_focus(&self, entries: &[Entry]) -> Vec<Pattern> {
        let mut patterns = Vec::new();
        let mut keyword_counts: HashMap<String, Vec<String>> = HashMap::new();

        // 简单的关键词提取
        for entry in entries {
            let words: Vec<&str> = entry.content
                .split(|c: char| c.is_whitespace() || c.is_ascii_punctuation())
                .filter(|w| w.len() >= 2)
                .collect();

            for word in words {
                keyword_counts
                    .entry(word.to_lowercase())
                    .or_default()
                    .push(entry.id.clone());
            }
        }

        // 找出高频关键词
        for (keyword, entry_ids) in keyword_counts {
            if entry_ids.len() >= 3 && keyword.len() >= 2 {
                // 过滤常见词
                let common_words = ["的", "是", "在", "有", "和", "了", "不", "这", "那", "我", "你"];
                if common_words.contains(&keyword.as_str()) {
                    continue;
                }

                let confidence = (entry_ids.len() as f64 / entries.len() as f64).min(1.0);
                if confidence > 0.1 {
                    patterns.push(Pattern {
                        id: uuid::Uuid::new_v4().to_string(),
                        pattern_type: PatternType::TopicFocus,
                        description: format!("你最近频繁提及「{}」", keyword),
                        confidence,
                        evidence: entry_ids.into_iter().take(5).collect(),
                        suggested_action: Some(format!("要不要创建一个关于「{}」的专题？", keyword)),
                        detected_at: chrono::Utc::now().timestamp(),
                    });
                }
            }
        }

        // 只返回前3个最相关的主题
        patterns.sort_by(|a, b| b.confidence.partial_cmp(&a.confidence).unwrap());
        patterns.truncate(3);
        patterns
    }

    /// 检测拖延行为
    fn detect_procrastination(&self, entries: &[Entry]) -> Option<Pattern> {
        let tasks: Vec<_> = entries.iter()
            .filter(|e| e.entry_type == "task")
            .collect();

        if tasks.len() < 3 {
            return None;
        }

        // 统计未完成的任务
        let pending_tasks: Vec<_> = tasks.iter()
            .filter(|t| t.status == "active")
            .collect();

        let now = chrono::Utc::now().timestamp();
        let one_week_ago = now - 7 * 24 * 3600;

        // 检查是否有超过一周未完成的任务
        let old_pending: Vec<_> = pending_tasks.iter()
            .filter(|t| t.created_at < one_week_ago)
            .collect();

        if old_pending.len() >= 2 {
            return Some(Pattern {
                id: uuid::Uuid::new_v4().to_string(),
                pattern_type: PatternType::Procrastination,
                description: format!("你有 {} 个任务超过一周未完成", old_pending.len()),
                confidence: (old_pending.len() as f64 / pending_tasks.len() as f64).min(1.0),
                evidence: old_pending.iter().map(|t| t.id.clone()).collect(),
                suggested_action: Some("试试把大任务拆分成小步骤？".to_string()),
                detected_at: now,
            });
        }

        None
    }

    /// 检测生产力模式
    fn detect_productivity_patterns(&self, entries: &[Entry]) -> Option<Pattern> {
        if entries.len() < 14 {
            return None;
        }

        let mut stats = TimeSlotStats::default();
        for entry in entries {
            stats.add(entry.created_at);
        }

        let peak_hour = stats.peak_hour();
        let weekday_names = ["周一", "周二", "周三", "周四", "周五", "周六", "周日"];
        let peak_day = stats.peak_weekday();

        Some(Pattern {
            id: uuid::Uuid::new_v4().to_string(),
            pattern_type: PatternType::ProductivityPeak,
            description: format!(
                "你的高产时段是 {}:00 和 {}",
                peak_hour, weekday_names[peak_day]
            ),
            confidence: 0.7,
            evidence: vec![],
            suggested_action: Some("安排重要任务在高产时段".to_string()),
            detected_at: chrono::Utc::now().timestamp(),
        })
    }

    /// 检测任务完成率
    fn detect_completion_rate(&self, entries: &[Entry]) -> Option<Pattern> {
        let tasks: Vec<_> = entries.iter()
            .filter(|e| e.entry_type == "task")
            .collect();

        if tasks.len() < 5 {
            return None;
        }

        let completed = tasks.iter().filter(|t| t.status == "completed").count();
        let rate = completed as f64 / tasks.len() as f64;

        let description = if rate >= 0.8 {
            "任务完成率很高，保持下去！"
        } else if rate >= 0.5 {
            "任务完成率中等，还有提升空间"
        } else {
            "任务完成率较低，建议减少任务数量"
        };

        Some(Pattern {
            id: uuid::Uuid::new_v4().to_string(),
            pattern_type: PatternType::CompletionRate,
            description: format!("{} ({}%)", description, (rate * 100.0) as u32),
            confidence: 0.9,
            evidence: vec![],
            suggested_action: if rate < 0.5 {
                Some("尝试使用番茄工作法提高专注度".to_string())
            } else {
                None
            },
            detected_at: chrono::Utc::now().timestamp(),
        })
    }
}

impl Default for PatternRecognizer {
    fn default() -> Self {
        Self::new(30)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_entry(id: &str, content: &str, entry_type: &str, status: &str, created_at: i64) -> Entry {
        Entry {
            id: id.to_string(),
            content: content.to_string(),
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
    fn test_time_slot_stats() {
        let mut stats = TimeSlotStats::default();
        
        // 模拟早上 9 点的多次记录
        let base = chrono::DateTime::parse_from_rfc3339("2025-01-01T09:00:00Z")
            .unwrap()
            .timestamp();
        
        for i in 0..10 {
            stats.add(base + i * 24 * 3600); // 连续 10 天
        }
        
        assert_eq!(stats.peak_hour(), 9);
    }

    #[test]
    fn test_procrastination_detection() {
        let recognizer = PatternRecognizer::new(30);
        let now = chrono::Utc::now().timestamp();
        let two_weeks_ago = now - 14 * 24 * 3600;

        let entries = vec![
            make_entry("1", "旧任务1", "task", "active", two_weeks_ago),
            make_entry("2", "旧任务2", "task", "active", two_weeks_ago),
            make_entry("3", "新任务", "task", "active", now),
        ];

        let pattern = recognizer.detect_procrastination(&entries);
        assert!(pattern.is_some());
        assert_eq!(pattern.unwrap().pattern_type, PatternType::Procrastination);
    }
}

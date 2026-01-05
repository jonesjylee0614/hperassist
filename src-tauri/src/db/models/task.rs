//! Task 数据模型

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Task {
    pub id: String,
    #[serde(rename = "entryId")]
    pub entry_id: Option<String>,
    pub title: String,
    pub description: Option<String>,
    pub status: String,
    pub priority: i32,
    #[serde(rename = "dueDate")]
    pub due_date: Option<i64>,
    #[serde(rename = "completedAt")]
    pub completed_at: Option<i64>,
    #[serde(rename = "securityLevel")]
    pub security_level: u8,
    pub tags: Vec<String>,
    #[serde(rename = "createdAt")]
    pub created_at: i64,
    #[serde(rename = "updatedAt")]
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateTaskRequest {
    pub title: String,
    pub description: Option<String>,
    pub priority: Option<i32>,
    #[serde(rename = "dueDate")]
    pub due_date: Option<i64>,
    #[serde(rename = "securityLevel")]
    pub security_level: Option<u8>,
    pub tags: Option<Vec<String>>,
    #[serde(rename = "entryId")]
    pub entry_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateTaskRequest {
    pub id: String,
    pub title: Option<String>,
    pub description: Option<String>,
    pub status: Option<String>,
    pub priority: Option<i32>,
    #[serde(rename = "dueDate")]
    pub due_date: Option<i64>,
    pub tags: Option<Vec<String>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TaskListQuery {
    pub status: Option<String>,
    pub priority: Option<i32>,
    #[serde(rename = "dueAfter")]
    pub due_after: Option<i64>,
    #[serde(rename = "dueBefore")]
    pub due_before: Option<i64>,
    #[serde(rename = "securityLevel")]
    pub security_level: Option<u8>,
    pub tags: Option<Vec<String>>,
    /// 分页：每页数量
    pub limit: Option<i64>,
    /// 分页：偏移量
    pub offset: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TodayScheduleItem {
    pub task: Task,
    #[serde(rename = "suggestedTime")]
    pub suggested_time: Option<String>,
    #[serde(rename = "energyRequired")]
    pub energy_required: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TodaySchedule {
    pub items: Vec<TodayScheduleItem>,
    #[serde(rename = "completedToday")]
    pub completed_today: i32,
    #[serde(rename = "totalToday")]
    pub total_today: i32,
    pub insights: Vec<String>,
}


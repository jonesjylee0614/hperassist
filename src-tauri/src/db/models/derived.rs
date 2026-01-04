//! Derived 数据模型

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntryDerived {
    pub id: String,
    #[serde(rename = "entryId")]
    pub entry_id: String,
    #[serde(rename = "deriveType")]
    pub derive_type: String,
    pub content: Option<String>,
    pub embedding: Option<Vec<f32>>,
    #[serde(rename = "createdAt")]
    pub created_at: i64,
}


//! 混合检索

/// 混合搜索引擎
/// Score = BM25(FTS) + VectorSim + TimeDecay + UserAffinity
pub struct HybridSearch;

impl HybridSearch {
    /// 计算时间衰减
    pub fn time_decay(timestamp: i64, half_life_days: f64) -> f64 {
        let now = chrono::Utc::now().timestamp_millis();
        let age_ms = (now - timestamp) as f64;
        let age_days = age_ms / (24.0 * 60.0 * 60.0 * 1000.0);
        
        0.5_f64.powf(age_days / half_life_days)
    }

    /// 合并 FTS 和向量搜索结果
    pub fn merge_results(
        fts_results: Vec<(String, f64)>,
        vector_results: Vec<(String, f32)>,
        fts_weight: f64,
        vector_weight: f64,
    ) -> Vec<(String, f64)> {
        use std::collections::HashMap;
        
        let mut scores: HashMap<String, f64> = HashMap::new();
        
        // 添加 FTS 分数
        for (id, score) in fts_results {
            *scores.entry(id).or_insert(0.0) += score * fts_weight;
        }
        
        // 添加向量分数
        for (id, score) in vector_results {
            *scores.entry(id).or_insert(0.0) += score as f64 * vector_weight;
        }
        
        // 排序
        let mut results: Vec<_> = scores.into_iter().collect();
        results.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        
        results
    }
}


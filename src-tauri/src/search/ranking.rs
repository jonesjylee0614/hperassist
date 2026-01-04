//! 排序算法

/// 搜索结果排序器
pub struct Ranker;

impl Ranker {
    /// 综合排序分数
    pub fn calculate_score(
        bm25_score: f64,
        vector_score: f64,
        time_decay: f64,
        user_affinity: f64,
    ) -> f64 {
        const BM25_WEIGHT: f64 = 0.3;
        const VECTOR_WEIGHT: f64 = 0.4;
        const TIME_WEIGHT: f64 = 0.2;
        const AFFINITY_WEIGHT: f64 = 0.1;
        
        bm25_score * BM25_WEIGHT
            + vector_score * VECTOR_WEIGHT
            + time_decay * TIME_WEIGHT
            + user_affinity * AFFINITY_WEIGHT
    }
}


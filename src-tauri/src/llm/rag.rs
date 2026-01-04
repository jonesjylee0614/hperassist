//! RAG (Retrieval-Augmented Generation) 上下文构建

/// RAG 引擎
pub struct RAGEngine;

impl RAGEngine {
    /// 构建 RAG 上下文
    pub fn build_context(query: &str, retrieved_docs: &[String], max_tokens: usize) -> String {
        let mut context = String::new();
        let mut token_count = 0;
        
        for doc in retrieved_docs {
            let doc_tokens = doc.len() / 4; // 粗略估计
            if token_count + doc_tokens > max_tokens {
                break;
            }
            context.push_str(doc);
            context.push_str("\n\n---\n\n");
            token_count += doc_tokens;
        }

        format!(
            "基于以下上下文回答问题：\n\n{}\n\n问题：{}\n\n回答：",
            context, query
        )
    }
}


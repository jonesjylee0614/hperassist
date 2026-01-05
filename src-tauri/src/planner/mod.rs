//! Planner 模块 - 最优美架构的实现
//!
//! ## 架构要点
//!
//! 1. **单入口 API** - 所有自然语言输入通过统一入口处理
//! 2. **强类型意图** - LLM 输出结构化 Plan，明确区分 READ/WRITE
//! 3. **读写双执行器** - ReadExecutor 和 WriteExecutor 完全隔离
//! 4. **系统级副作用门控** - 在执行前决定 READ/WRITE/CLARIFY
//! 5. **一等澄清机制** - CLARIFY 是正常流程的一部分
//!
//! ## 请求链路
//!
//! ```text
//! 用户输入
//! → IntentPlanner (LLM 输出 Plan JSON)
//! → SideEffectGuard (READ/WRITE/CLARIFY)
//! → ReadExecutor 或 WriteExecutor
//! → 返回结果（必要时包含 next_question）
//! ```

pub mod types;
pub mod planner;
pub mod guard;
pub mod executor;

// 重导出核心类型
pub use types::*;
pub use planner::{IntentPlanner, PlannerConfig, PlannerContext};
pub use guard::{SideEffectGuard, GuardConfig};
pub use executor::{ReadExecutor, WriteExecutor};

use crate::db::Database;
use crate::flow::FlowManager;
use std::sync::Arc;

/// AI Chat 请求
#[derive(Debug, Clone, serde::Deserialize)]
pub struct AIChatRequest {
    /// 用户输入
    pub input: String,
    /// 会话 ID（可选）
    pub session_id: Option<String>,
    /// 确认令牌（用于高风险操作的二次确认）
    pub confirmation_token: Option<String>,
    /// 是否使用 LLM（默认 true）
    pub use_llm: Option<bool>,
}

/// AI Chat 响应
#[derive(Debug, Clone, serde::Serialize)]
pub struct AIChatResponse {
    /// 是否成功
    pub success: bool,
    /// 消息
    pub message: String,
    /// 数据
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<serde_json::Value>,
    /// 建议
    #[serde(default)]
    pub suggestions: Vec<String>,
    /// 执行追踪
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trace: Option<ExecutionTrace>,
    /// 需要澄清
    pub needs_clarification: bool,
    /// 澄清问题
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clarification: Option<ClarificationResponse>,
    /// 会话 ID
    pub session_id: String,
    /// 处理时间（毫秒）
    pub processing_time_ms: u64,
}

/// 澄清响应
#[derive(Debug, Clone, serde::Serialize)]
pub struct ClarificationResponse {
    /// 问题
    pub question: String,
    /// 选项
    pub options: Vec<ClarifyOption>,
}

/// AI Chat 处理器
pub struct AIChatHandler {
    planner: IntentPlanner,
    guard: SideEffectGuard,
    read_executor: ReadExecutor,
    write_executor: WriteExecutor,
    /// P2-1: FlowManager 用于保存和恢复 pending_plan
    flow_manager: Option<Arc<FlowManager>>,
}

impl AIChatHandler {
    /// 创建新的处理器
    pub fn new(db: Arc<Database>) -> Self {
        Self {
            planner: IntentPlanner::new(),
            guard: SideEffectGuard::new(),
            read_executor: ReadExecutor::new(db.clone()),
            write_executor: WriteExecutor::new(db),
            flow_manager: None,
        }
    }

    /// P2-1: 设置 FlowManager
    pub fn with_flow_manager(mut self, flow_manager: Arc<FlowManager>) -> Self {
        self.flow_manager = Some(flow_manager);
        self
    }

    /// 处理用户输入 - 核心方法
    pub async fn handle(&self, request: AIChatRequest) -> AIChatResponse {
        let start = std::time::Instant::now();
        let session_id = request.session_id.unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
        let mut trace = ExecutionTrace::new(&session_id, &request.input);

        // P2-1: 检查是否有待续接的 flow
        if let Some(flow_manager) = &self.flow_manager {
            if let Ok(Some(flow)) = flow_manager.get_active_flow(&session_id).await {
                // 尝试从 flow 恢复
                if let Some(pending_plan_json) = &flow.pending_plan {
                    if let Ok(pending_plan) = serde_json::from_str::<Plan>(pending_plan_json) {
                        // 用用户输入填充缺失的槽位
                        let filled_plan = self.fill_pending_plan(&pending_plan, &request.input);
                        
                        // 完成 flow
                        let _ = flow_manager.complete_flow(&flow.flow_id).await;
                        
                        // 重新检查门控
                        let decision = self.guard.check(&filled_plan, &request.input, request.confirmation_token.as_deref());
                        
                        return self.execute_decision(decision, &session_id, trace, start).await;
                    }
                }
            }
        }

        // 1. Plan：将用户输入转换为结构化 Plan
        let plan = match self.planner.plan(&request.input, None).await {
            Ok(p) => {
                trace = trace.with_plan(p.clone());
                p
            }
            Err(e) => {
                trace = trace.with_error(&e.to_string());
                return AIChatResponse {
                    success: false,
                    message: format!("无法理解您的意图: {}", e),
                    data: None,
                    suggestions: vec![
                        "请尝试更明确的表达".to_string(),
                        "查看帮助".to_string(),
                    ],
                    trace: Some(trace),
                    needs_clarification: false,
                    clarification: None,
                    session_id,
                    processing_time_ms: start.elapsed().as_millis() as u64,
                };
            }
        };

        // 2. Guard：副作用门控
        let decision = self.guard.check(&plan, &request.input, request.confirmation_token.as_deref());
        trace = trace.with_guard_decision(
            &format!("{:?}", &decision).split('{').next().unwrap_or("Unknown"),
            &plan.reasoning.clone().unwrap_or_default(),
            matches!(&decision, GuardDecision::Clarify { .. }),
        );

        // 3. Execute：根据门控决策执行
        self.execute_decision(decision, &session_id, trace, start).await
    }

    /// P2-1: 执行门控决策
    async fn execute_decision(
        &self,
        decision: GuardDecision,
        session_id: &str,
        mut trace: ExecutionTrace,
        start: std::time::Instant,
    ) -> AIChatResponse {
        match decision {
            GuardDecision::ExecuteRead { plan } => {
                match self.read_executor.execute(&plan).await {
                    Ok(result) => {
                        trace = trace.with_result(result.clone());
                        AIChatResponse {
                            success: result.success,
                            message: result.message,
                            data: result.data,
                            suggestions: result.suggestions,
                            trace: Some(trace),
                            needs_clarification: false,
                            clarification: None,
                            session_id: session_id.to_string(),
                            processing_time_ms: start.elapsed().as_millis() as u64,
                        }
                    }
                    Err(e) => {
                        trace = trace.with_error(&e.to_string());
                        AIChatResponse {
                            success: false,
                            message: format!("执行失败: {}", e),
                            data: None,
                            suggestions: vec!["重试".to_string()],
                            trace: Some(trace),
                            needs_clarification: false,
                            clarification: None,
                            session_id: session_id.to_string(),
                            processing_time_ms: start.elapsed().as_millis() as u64,
                        }
                    }
                }
            }
            GuardDecision::ExecuteWrite { plan, confirmation_token } => {
                match self.write_executor.execute(&plan, confirmation_token.as_deref()).await {
                    Ok(result) => {
                        trace = trace.with_result(result.clone());
                        AIChatResponse {
                            success: result.success,
                            message: result.message,
                            data: result.data,
                            suggestions: result.suggestions,
                            trace: Some(trace),
                            needs_clarification: false,
                            clarification: None,
                            session_id: session_id.to_string(),
                            processing_time_ms: start.elapsed().as_millis() as u64,
                        }
                    }
                    Err(e) => {
                        trace = trace.with_error(&e.to_string());
                        AIChatResponse {
                            success: false,
                            message: format!("执行失败: {}", e),
                            data: None,
                            suggestions: vec!["重试".to_string()],
                            trace: Some(trace),
                            needs_clarification: false,
                            clarification: None,
                            session_id: session_id.to_string(),
                            processing_time_ms: start.elapsed().as_millis() as u64,
                        }
                    }
                }
            }
            GuardDecision::Clarify { question, options, original_input: _, partial_plan } => {
                // P2-1: 保存 pending_plan 到 flows
                if let (Some(flow_manager), Some(plan)) = (&self.flow_manager, &partial_plan) {
                    let plan_json = serde_json::to_string(plan).unwrap_or_default();
                    let _ = flow_manager.create_pending_plan_flow(session_id, &plan_json).await;
                }

                AIChatResponse {
                    success: true,
                    message: question.clone(),
                    data: partial_plan.as_ref().map(|p| serde_json::to_value(p).unwrap_or_default()),
                    suggestions: options.iter().map(|o| o.label.clone()).collect(),
                    trace: Some(trace),
                    needs_clarification: true,
                    clarification: Some(ClarificationResponse {
                        question,
                        options,
                    }),
                    session_id: session_id.to_string(),
                    processing_time_ms: start.elapsed().as_millis() as u64,
                }
            }
        }
    }

    /// P2-1: 填充 pending plan 的缺失槽位
    fn fill_pending_plan(&self, pending_plan: &Plan, user_input: &str) -> Plan {
        use crate::planner::types::WriteOperation;
        
        let mut filled = pending_plan.clone();
        
        // 简单的槽位填充逻辑
        // 如果用户输入看起来像时间，尝试填充 due_date
        if user_input.contains("明天") || user_input.contains("下周") || user_input.contains("点") {
            filled.args.insert("due_date_text".to_string(), serde_json::json!(user_input));
        }
        
        // 如果是任务创建操作且没有标题，填充 title
        let is_create = matches!(filled.write_operation, Some(WriteOperation::Create));
        if !user_input.is_empty() && is_create {
            if !filled.args.contains_key("title") {
                filled.args.insert("title".to_string(), serde_json::json!(user_input));
            }
        }
        
        filled
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_request_deserialization() {
        let json = r#"{"input": "查看我的任务", "use_llm": false}"#;
        let request: AIChatRequest = serde_json::from_str(json).unwrap();
        assert_eq!(request.input, "查看我的任务");
        assert_eq!(request.use_llm, Some(false));
    }
}

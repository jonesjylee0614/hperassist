//! Agent 步骤执行器
//!
//! 负责执行计划中的每个步骤

use std::collections::HashMap;
use super::planner::{AgentPlan, PlanStep, StepStatus, PlanStatus};
use super::rollback::RollbackManager;
use crate::error::{AppError, AppResult};
use crate::db::Database;
use std::sync::Arc;

/// 工具执行函数类型
pub type ToolFn = Box<dyn Fn(&serde_json::Value) -> AppResult<serde_json::Value> + Send + Sync>;

/// 异步工具执行函数类型
pub type AsyncToolFn = Box<dyn Fn(serde_json::Value) -> std::pin::Pin<Box<dyn std::future::Future<Output = AppResult<serde_json::Value>> + Send>> + Send + Sync>;

/// 执行上下文
pub struct ExecutionContext {
    /// 步骤执行结果
    pub results: HashMap<String, serde_json::Value>,
    /// 变量存储
    pub variables: HashMap<String, serde_json::Value>,
}

impl ExecutionContext {
    pub fn new() -> Self {
        Self {
            results: HashMap::new(),
            variables: HashMap::new(),
        }
    }

    /// 获取步骤结果
    pub fn get_result(&self, step_id: &str) -> Option<&serde_json::Value> {
        self.results.get(step_id)
    }

    /// 设置步骤结果
    pub fn set_result(&mut self, step_id: String, result: serde_json::Value) {
        self.results.insert(step_id, result);
    }
}

impl Default for ExecutionContext {
    fn default() -> Self {
        Self::new()
    }
}

/// 步骤执行器
pub struct Executor {
    /// 数据库连接
    db: Option<Arc<Database>>,
    /// 回滚管理器
    rollback_manager: RollbackManager,
}

impl Executor {
    /// 创建执行器
    pub fn new(db: Option<Arc<Database>>) -> Self {
        Self {
            db,
            rollback_manager: RollbackManager::new(),
        }
    }

    /// 执行完整计划
    pub async fn execute_plan(&mut self, plan: &mut AgentPlan) -> AppResult<()> {
        plan.status = PlanStatus::Running;
        let mut context = ExecutionContext::new();

        // 按顺序执行步骤
        let mut sorted_steps: Vec<_> = plan.steps.iter().cloned().collect();
        sorted_steps.sort_by_key(|s| s.order);

        for step in &mut sorted_steps {
            // 检查依赖是否完成
            for dep_id in &step.depends_on {
                if !context.results.contains_key(dep_id) {
                    step.status = StepStatus::Skipped;
                    step.error = Some(format!("依赖步骤 {} 未完成", dep_id));
                    continue;
                }
            }

            // 执行步骤
            match self.execute_step(step, &mut context).await {
                Ok(result) => {
                    step.status = StepStatus::Success;
                    step.result = Some(result.clone());
                    context.set_result(step.id.clone(), result);
                }
                Err(e) => {
                    step.status = StepStatus::Failed;
                    step.error = Some(e.to_string());
                    
                    // 执行回滚
                    if let Err(rollback_err) = self.rollback_manager.rollback_all().await {
                        tracing::error!("Rollback failed: {}", rollback_err);
                    }
                    
                    plan.status = PlanStatus::Failed;
                    return Err(e);
                }
            }
        }

        // 更新原计划的步骤状态
        for (i, step) in sorted_steps.into_iter().enumerate() {
            if i < plan.steps.len() {
                plan.steps[i] = step;
            }
        }

        plan.status = PlanStatus::Completed;
        Ok(())
    }

    /// 执行单个步骤
    pub async fn execute_step(
        &mut self,
        step: &PlanStep,
        context: &mut ExecutionContext,
    ) -> AppResult<serde_json::Value> {
        tracing::info!("Executing step: {} - {}", step.id, step.description);

        // 替换参数中的变量引用
        let params = self.resolve_parameters(&step.parameters, context)?;

        // 根据工具名执行
        let result = match step.tool.as_str() {
            "create_entry" => self.tool_create_entry(&params).await,
            "search_entries" => self.tool_search_entries(&params).await,
            "update_entry" => self.tool_update_entry(&params).await,
            "send_notification" => self.tool_send_notification(&params).await,
            "schedule_reminder" => self.tool_schedule_reminder(&params).await,
            "generate_summary" => self.tool_generate_summary(&params).await,
            _ => Err(AppError::Internal(format!("Unknown tool: {}", step.tool))),
        };

        match &result {
            Ok(_) => tracing::info!("Step {} completed successfully", step.id),
            Err(e) => tracing::error!("Step {} failed: {}", step.id, e),
        }

        result
    }

    /// 解析参数中的变量引用
    fn resolve_parameters(
        &self,
        params: &serde_json::Value,
        context: &ExecutionContext,
    ) -> AppResult<serde_json::Value> {
        // 如果是字符串，检查是否有 ${step_id.field} 引用
        if let Some(s) = params.as_str() {
            if s.starts_with("${") && s.ends_with("}") {
                let path = &s[2..s.len() - 1];
                let parts: Vec<&str> = path.split('.').collect();
                
                if parts.len() >= 1 {
                    if let Some(result) = context.get_result(parts[0]) {
                        if parts.len() == 1 {
                            return Ok(result.clone());
                        }
                        // 支持嵌套字段访问
                        let mut current = result;
                        for part in &parts[1..] {
                            if let Some(next) = current.get(part) {
                                current = next;
                            } else {
                                break;
                            }
                        }
                        return Ok(current.clone());
                    }
                }
            }
            return Ok(params.clone());
        }

        // 如果是对象，递归处理
        if let Some(obj) = params.as_object() {
            let mut resolved = serde_json::Map::new();
            for (key, value) in obj {
                resolved.insert(key.clone(), self.resolve_parameters(value, context)?);
            }
            return Ok(serde_json::Value::Object(resolved));
        }

        // 如果是数组，递归处理
        if let Some(arr) = params.as_array() {
            let resolved: Result<Vec<_>, _> = arr
                .iter()
                .map(|v| self.resolve_parameters(v, context))
                .collect();
            return Ok(serde_json::Value::Array(resolved?));
        }

        Ok(params.clone())
    }

    // ==================== 工具实现 ====================

    /// 创建条目
    async fn tool_create_entry(&mut self, params: &serde_json::Value) -> AppResult<serde_json::Value> {
        let content = params.get("content")
            .and_then(|v| v.as_str())
            .ok_or_else(|| AppError::InvalidArgument("Missing content".to_string()))?;
        
        let entry_type = params.get("entry_type")
            .and_then(|v| v.as_str())
            .unwrap_or("idea");

        let id = uuid::Uuid::new_v4().to_string();
        
        // TODO: 通过 Tauri command 调用数据库操作
        // 目前返回模拟结果
        tracing::info!("Creating entry: type={}, content={}", entry_type, content);

        Ok(serde_json::json!({
            "success": true,
            "id": id,
            "entry_type": entry_type,
            "message": "Entry created"
        }))
    }

    /// 搜索条目
    async fn tool_search_entries(&self, params: &serde_json::Value) -> AppResult<serde_json::Value> {
        let query = params.get("query")
            .and_then(|v| v.as_str())
            .unwrap_or("");

        // TODO: 通过 Tauri command 调用数据库搜索
        tracing::info!("Searching entries: query={}", query);

        Ok(serde_json::json!({
            "success": true,
            "entries": [],
            "total": 0,
            "query": query,
            "message": "Search completed"
        }))
    }

    /// 更新条目
    async fn tool_update_entry(&mut self, params: &serde_json::Value) -> AppResult<serde_json::Value> {
        let id = params.get("id")
            .and_then(|v| v.as_str())
            .ok_or_else(|| AppError::InvalidArgument("Missing id".to_string()))?;

        // TODO: 通过 Tauri command 调用数据库更新
        tracing::info!("Updating entry: id={}", id);

        Ok(serde_json::json!({
            "success": true,
            "id": id,
            "message": "Entry updated"
        }))
    }

    /// 发送通知
    async fn tool_send_notification(&self, params: &serde_json::Value) -> AppResult<serde_json::Value> {
        let title = params.get("title")
            .and_then(|v| v.as_str())
            .unwrap_or("HyperAssist");
        
        let body = params.get("body")
            .and_then(|v| v.as_str())
            .unwrap_or("");

        tracing::info!("Notification: {} - {}", title, body);

        // TODO: 集成系统通知
        
        Ok(serde_json::json!({
            "success": true,
            "message": "Notification sent"
        }))
    }

    /// 设置提醒
    async fn tool_schedule_reminder(&self, params: &serde_json::Value) -> AppResult<serde_json::Value> {
        let message = params.get("message")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        
        let time = params.get("time")
            .and_then(|v| v.as_str())
            .unwrap_or("");

        tracing::info!("Reminder scheduled: {} at {}", message, time);

        // TODO: 集成调度系统
        
        Ok(serde_json::json!({
            "success": true,
            "reminder_id": uuid::Uuid::new_v4().to_string(),
            "message": "Reminder scheduled"
        }))
    }

    /// 生成摘要
    async fn tool_generate_summary(&self, params: &serde_json::Value) -> AppResult<serde_json::Value> {
        let summary_type = params.get("summary_type")
            .and_then(|v| v.as_str())
            .unwrap_or("custom");

        // TODO: 调用 AI 生成摘要
        
        Ok(serde_json::json!({
            "success": true,
            "summary_type": summary_type,
            "content": "摘要生成中...",
            "message": "Summary generation initiated"
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_execute_step() {
        let mut executor = Executor::new(None);
        let mut context = ExecutionContext::new();

        let step = PlanStep {
            id: "test-1".to_string(),
            order: 1,
            description: "Test notification".to_string(),
            tool: "send_notification".to_string(),
            parameters: serde_json::json!({
                "title": "Test",
                "body": "This is a test"
            }),
            depends_on: vec![],
            status: StepStatus::Pending,
            result: None,
            error: None,
        };

        let result = executor.execute_step(&step, &mut context).await;
        assert!(result.is_ok());
    }

    #[test]
    fn test_resolve_parameters() {
        let executor = Executor::new(None);
        let mut context = ExecutionContext::new();
        
        context.set_result("step-1".to_string(), serde_json::json!({
            "id": "entry-123",
            "content": "Hello"
        }));

        let params = serde_json::json!({
            "entry_id": "${step-1.id}",
            "text": "static text"
        });

        let resolved = executor.resolve_parameters(&params, &context).unwrap();
        assert_eq!(resolved["entry_id"], "entry-123");
        assert_eq!(resolved["text"], "static text");
    }
}

//! Flow 类型定义

use std::collections::HashMap;
use serde::{Deserialize, Serialize};

use crate::conversation::types::{IntentV2, SlotValue, MissingSlot};
use crate::agent::planner::AgentPlan;

/// 流程类型
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FlowType {
    /// 创建任务
    CreateTask,
    /// 创建日程
    CreateCalendarEvent,
    /// 创建记录
    CreateNote,
    /// 搜索
    Search,
    /// 多步骤 Agent 任务
    AgentTask,
    /// 确认操作
    Confirmation,
}

impl Default for FlowType {
    fn default() -> Self {
        Self::CreateTask
    }
}

/// 流程状态
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FlowStatus {
    /// 收集槽位中
    CollectingSlots,
    /// 等待确认
    AwaitingConfirmation,
    /// 执行中
    Executing,
    /// 已完成
    Completed,
    /// 已取消
    Cancelled,
    /// 已过期
    Expired,
    /// 暂停（等待用户输入）
    Paused,
}

impl Default for FlowStatus {
    fn default() -> Self {
        Self::CollectingSlots
    }
}

/// 槽位快照（用于回退）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlotSnapshot {
    /// 步骤编号
    pub step: u32,
    /// 槽位状态
    pub slots: HashMap<String, SlotValue>,
    /// 快照时间
    pub timestamp: i64,
}

/// 短期事务状态
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FlowState {
    /// 流程 ID
    pub flow_id: String,
    /// 关联的 Session ID
    pub session_id: String,
    /// 关联的 Trace ID
    pub trace_id: String,

    // === 流程定义 ===
    /// 流程类型
    pub flow_type: FlowType,
    /// 当前步骤
    pub current_step: u32,
    /// 总步骤数（预估）
    pub total_steps: u32,
    /// 步骤描述
    pub step_descriptions: Vec<String>,

    // === 意图快照 ===
    /// 原始意图
    pub original_intent: Option<IntentV2>,

    // === 槽位收集 ===
    /// 已收集的槽位
    pub collected_slots: HashMap<String, SlotValue>,
    /// 待收集的槽位
    pub pending_slots: Vec<MissingSlot>,
    /// 当前正在收集的槽位
    pub current_slot: Option<String>,

    // === 生成的计划 ===
    /// 执行计划（如果已生成）
    pub plan: Option<AgentPlan>,
    /// 计划执行进度
    pub plan_step_index: Option<u32>,
    /// P2-1: v3 Planner 的 pending_plan（JSON 字符串）
    #[serde(default)]
    pub pending_plan: Option<String>,

    // === 生命周期 ===
    /// 创建时间
    pub created_at: i64,
    /// 更新时间
    pub updated_at: i64,
    /// 过期时间（TTL）
    pub expires_at: i64,
    /// 流程状态
    pub status: FlowStatus,

    // === 回退支持 ===
    /// 历史槽位快照
    pub slot_history: Vec<SlotSnapshot>,
    /// 最大回退步数
    pub max_rollback_steps: u32,

    // === 澄清追踪 ===
    /// 澄清轮次
    pub clarification_count: u32,
    /// 最大澄清轮次
    pub max_clarification_count: u32,
}

impl FlowState {
    /// 创建新的 Flow
    pub fn new(session_id: &str, trace_id: &str, flow_type: FlowType) -> Self {
        let now = chrono::Utc::now().timestamp_millis();
        let expires_at = now + 10 * 60 * 1000; // 默认 10 分钟过期

        Self {
            flow_id: uuid::Uuid::new_v4().to_string(),
            session_id: session_id.to_string(),
            trace_id: trace_id.to_string(),
            flow_type,
            current_step: 0,
            total_steps: 1,
            step_descriptions: Vec::new(),
            original_intent: None,
            collected_slots: HashMap::new(),
            pending_slots: Vec::new(),
            current_slot: None,
            plan: None,
            plan_step_index: None,
            pending_plan: None, // P2-1
            created_at: now,
            updated_at: now,
            expires_at,
            status: FlowStatus::CollectingSlots,
            slot_history: Vec::new(),
            max_rollback_steps: 5,
            clarification_count: 0,
            max_clarification_count: 3,
        }
    }

    /// 从意图创建 Flow
    pub fn from_intent(session_id: &str, intent: &IntentV2) -> Self {
        let flow_type = Self::determine_flow_type(intent);
        let mut flow = Self::new(session_id, &intent.trace_id, flow_type);
        
        flow.original_intent = Some(intent.clone());
        flow.collected_slots = intent.slots.clone();
        flow.pending_slots = intent.missing_slots.clone();
        
        if !flow.pending_slots.is_empty() {
            flow.current_slot = Some(flow.pending_slots[0].name.clone());
        }
        
        flow
    }

    /// 根据意图确定流程类型
    fn determine_flow_type(intent: &IntentV2) -> FlowType {
        use crate::conversation::types::{IntentDomain, IntentAction};
        
        match (&intent.domain, &intent.action) {
            (IntentDomain::Task, IntentAction::Create) => FlowType::CreateTask,
            (IntentDomain::Calendar, IntentAction::Create) => FlowType::CreateCalendarEvent,
            (IntentDomain::Note, IntentAction::Create) => FlowType::CreateNote,
            (IntentDomain::Search, _) => FlowType::Search,
            _ => FlowType::AgentTask,
        }
    }

    /// 检查是否过期
    pub fn is_expired(&self) -> bool {
        chrono::Utc::now().timestamp_millis() > self.expires_at
    }

    /// 检查是否活跃
    pub fn is_active(&self) -> bool {
        !self.is_expired() && matches!(
            self.status,
            FlowStatus::CollectingSlots | FlowStatus::AwaitingConfirmation | FlowStatus::Paused
        )
    }

    /// 更新时间戳
    fn touch(&mut self) {
        self.updated_at = chrono::Utc::now().timestamp_millis();
    }

    /// 延长过期时间
    pub fn extend_expiry(&mut self, minutes: i64) {
        let now = chrono::Utc::now().timestamp_millis();
        self.expires_at = now + minutes * 60 * 1000;
        self.touch();
    }

    /// 添加槽位值
    pub fn add_slot(&mut self, name: &str, value: SlotValue) {
        // 保存快照
        self.save_snapshot();
        
        // 添加槽位
        self.collected_slots.insert(name.to_string(), value);
        
        // 从待收集列表移除
        self.pending_slots.retain(|s| s.name != name);
        
        // 更新当前槽位
        self.current_slot = self.pending_slots.first().map(|s| s.name.clone());
        
        self.touch();
    }

    /// 获取下一个待收集的槽位
    pub fn next_pending_slot(&self) -> Option<&MissingSlot> {
        self.pending_slots.first()
    }

    /// 检查所有必填槽位是否已收集
    pub fn all_required_filled(&self) -> bool {
        self.pending_slots.iter().filter(|s| s.is_required).count() == 0
    }

    /// 保存槽位快照
    pub fn save_snapshot(&mut self) {
        let snapshot = SlotSnapshot {
            step: self.current_step,
            slots: self.collected_slots.clone(),
            timestamp: chrono::Utc::now().timestamp_millis(),
        };
        
        self.slot_history.push(snapshot);
        
        // 限制历史大小
        if self.slot_history.len() > self.max_rollback_steps as usize {
            self.slot_history.remove(0);
        }
    }

    /// 回退到上一步
    pub fn step_back(&mut self) -> bool {
        if let Some(snapshot) = self.slot_history.pop() {
            // 计算被移除的槽位
            let removed_slots: Vec<_> = self.collected_slots.keys()
                .filter(|k| !snapshot.slots.contains_key(*k))
                .cloned()
                .collect();
            
            // 恢复槽位
            self.collected_slots = snapshot.slots;
            self.current_step = snapshot.step;
            
            // 将移除的槽位加回待收集列表
            if let Some(intent) = &self.original_intent {
                for slot_name in removed_slots {
                    if let Some(missing) = intent.missing_slots.iter().find(|s| s.name == slot_name) {
                        if !self.pending_slots.iter().any(|s: &MissingSlot| s.name == slot_name) {
                            self.pending_slots.push(missing.clone());
                        }
                    }
                }
            }
            
            // 更新当前槽位
            self.current_slot = self.pending_slots.first().map(|s| s.name.clone());
            
            self.touch();
            true
        } else {
            false
        }
    }

    /// 取消流程
    pub fn cancel(&mut self) {
        self.status = FlowStatus::Cancelled;
        self.touch();
    }

    /// 标记为过期
    pub fn expire(&mut self) {
        self.status = FlowStatus::Expired;
        self.touch();
    }

    /// 标记为完成
    pub fn complete(&mut self) {
        self.status = FlowStatus::Completed;
        self.touch();
    }

    /// 开始执行
    pub fn start_execution(&mut self) {
        self.status = FlowStatus::Executing;
        self.touch();
    }

    /// 等待确认
    pub fn await_confirmation(&mut self) {
        self.status = FlowStatus::AwaitingConfirmation;
        self.touch();
    }

    /// 暂停
    pub fn pause(&mut self) {
        self.status = FlowStatus::Paused;
        self.touch();
    }

    /// 恢复
    pub fn resume(&mut self) {
        if matches!(self.status, FlowStatus::Paused) {
            self.status = FlowStatus::CollectingSlots;
            self.touch();
        }
    }

    /// 增加澄清计数
    pub fn increment_clarification(&mut self) -> bool {
        self.clarification_count += 1;
        self.touch();
        self.clarification_count <= self.max_clarification_count
    }

    /// 是否超过澄清限制
    pub fn is_over_clarification_limit(&self) -> bool {
        self.clarification_count >= self.max_clarification_count
    }

    /// 设置计划
    pub fn set_plan(&mut self, plan: AgentPlan) {
        self.plan = Some(plan);
        self.plan_step_index = Some(0);
        self.touch();
    }

    /// 推进计划步骤
    pub fn advance_plan_step(&mut self) -> Option<u32> {
        if let Some(idx) = self.plan_step_index.as_mut() {
            *idx += 1;
            let result = *idx;
            self.touch();
            Some(result)
        } else {
            None
        }
    }
}

impl Default for FlowState {
    fn default() -> Self {
        Self::new("", "", FlowType::CreateTask)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conversation::types::SlotSource;

    #[test]
    fn test_flow_creation() {
        let flow = FlowState::new("session_1", "trace_1", FlowType::CreateTask);
        
        assert!(!flow.flow_id.is_empty());
        assert_eq!(flow.session_id, "session_1");
        assert_eq!(flow.flow_type, FlowType::CreateTask);
        assert_eq!(flow.status, FlowStatus::CollectingSlots);
        assert!(!flow.is_expired());
    }

    #[test]
    fn test_add_slot() {
        let mut flow = FlowState::new("session_1", "trace_1", FlowType::CreateTask);
        flow.pending_slots.push(MissingSlot {
            name: "title".to_string(),
            is_required: true,
            description: "任务标题".to_string(),
            default_value: None,
        });

        flow.add_slot("title", SlotValue {
            value: serde_json::Value::String("测试任务".to_string()),
            confidence: 0.9,
            source: SlotSource::Extracted,
        });

        assert!(flow.collected_slots.contains_key("title"));
        assert!(flow.pending_slots.is_empty());
    }

    #[test]
    fn test_step_back() {
        let mut flow = FlowState::new("session_1", "trace_1", FlowType::CreateTask);
        
        // 添加两个槽位
        flow.add_slot("title", SlotValue {
            value: serde_json::Value::String("任务1".to_string()),
            confidence: 0.9,
            source: SlotSource::Extracted,
        });
        flow.add_slot("due_time", SlotValue {
            value: serde_json::Value::String("明天".to_string()),
            confidence: 0.8,
            source: SlotSource::Extracted,
        });

        assert_eq!(flow.collected_slots.len(), 2);
        assert_eq!(flow.slot_history.len(), 2);

        // 回退
        assert!(flow.step_back());
        assert_eq!(flow.collected_slots.len(), 1);
        assert!(flow.collected_slots.contains_key("title"));
        assert!(!flow.collected_slots.contains_key("due_time"));
    }

    #[test]
    fn test_cancel() {
        let mut flow = FlowState::new("session_1", "trace_1", FlowType::CreateTask);
        
        flow.cancel();
        
        assert_eq!(flow.status, FlowStatus::Cancelled);
        assert!(!flow.is_active());
    }

    #[test]
    fn test_expiry() {
        let mut flow = FlowState::new("session_1", "trace_1", FlowType::CreateTask);
        
        // 设置为已过期
        flow.expires_at = chrono::Utc::now().timestamp_millis() - 1000;
        
        assert!(flow.is_expired());
        assert!(!flow.is_active());
    }

    #[test]
    fn test_clarification_limit() {
        let mut flow = FlowState::new("session_1", "trace_1", FlowType::CreateTask);
        flow.max_clarification_count = 3;
        
        assert!(flow.increment_clarification()); // 1
        assert!(flow.increment_clarification()); // 2
        assert!(flow.increment_clarification()); // 3
        assert!(!flow.increment_clarification()); // 4 - 超限
        
        assert!(flow.is_over_clarification_limit());
    }
}


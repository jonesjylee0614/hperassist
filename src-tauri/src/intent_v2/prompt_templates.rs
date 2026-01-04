//! Prompt 模板管理
//!
//! 意图分类和槽位提取的 Prompt 模板

/// 意图分类 Prompt 模板
pub struct IntentClassifyPrompt;

impl IntentClassifyPrompt {
    /// 生成意图分类 Prompt
    pub fn generate(user_input: &str, context: Option<&str>) -> String {
        let context_section = context
            .map(|c| format!("\n## 上下文\n{}\n", c))
            .unwrap_or_default();

        format!(
            r#"你是一个意图分类助手。请分析用户输入并返回结构化的意图分类结果。

## 可用的意图领域（domain）
- task: 任务管理（创建、完成、删除、列出任务）
- calendar: 日历事件（创建、查看日程）
- note: 记录（创建笔记、想法、知识）
- search: 搜索（搜索记录、任务）
- device: 设备/设置（系统设置）
- chat: 闲聊/问答（无特定操作）

## 可用的动作（action）
- create: 创建新内容
- update: 更新现有内容
- delete: 删除内容
- complete: 完成任务
- list: 列出内容
- query: 查询/搜索
- none: 无具体动作（闲聊）
{context_section}
## 用户输入
"{user_input}"

## 输出要求
请返回 JSON 格式：
```json
{{
  "domain": "task|calendar|note|search|device|chat",
  "action": "create|update|delete|complete|list|query|none",
  "confidence": 0.0-1.0,
  "reasoning": "分析过程",
  "is_statement": true|false,
  "needs_clarification": true|false,
  "clarification_reasons": ["原因1", "原因2"],
  "extracted_slots": {{
    "title": "提取的标题",
    "time": "提取的时间",
    "content": "提取的内容"
  }},
  "missing_required_slots": ["槽位名"],
  "candidates": [
    {{"domain": "...", "action": "...", "confidence": 0.x}}
  ]
}}
```

## 判断规则
1. 如果输入是陈述句（如"一会跑步"、"今天有点累"）且可能被误解为命令，设置 is_statement=true 且 needs_clarification=true
2. 如果多个意图都可能，在 candidates 中列出置信度前 3 的候选
3. 如果是写入操作但缺少关键信息（如任务标题、时间），列出 missing_required_slots
4. confidence 低于 0.75 时设置 needs_clarification=true

只返回 JSON，不要其他内容："#,
            context_section = context_section,
            user_input = user_input
        )
    }

    /// 生成简化版 Prompt（用于快速分类）
    pub fn generate_quick(user_input: &str) -> String {
        format!(
            r#"分类用户输入的意图。
输入："{}"
返回 JSON：{{"domain":"task|calendar|note|search|chat","action":"create|update|delete|list|query|none","confidence":0.x}}
只返回 JSON："#,
            user_input
        )
    }
}

/// 槽位提取 Prompt 模板
pub struct SlotExtractPrompt;

impl SlotExtractPrompt {
    /// 生成槽位提取 Prompt
    pub fn generate(
        user_input: &str,
        domain: &str,
        action: &str,
        slot_schema: &SlotSchema,
    ) -> String {
        let required_slots: Vec<_> = slot_schema
            .slots
            .iter()
            .filter(|s| s.required)
            .map(|s| format!("- {}: {} (必填)", s.name, s.description))
            .collect();

        let optional_slots: Vec<_> = slot_schema
            .slots
            .iter()
            .filter(|s| !s.required)
            .map(|s| format!("- {}: {} (可选)", s.name, s.description))
            .collect();

        format!(
            r#"从用户输入中提取槽位信息。

## 意图
领域：{domain}
动作：{action}

## 槽位定义
### 必填槽位
{required_slots}

### 可选槽位
{optional_slots}

## 用户输入
"{user_input}"

## 输出要求
返回 JSON：
```json
{{
  "slots": {{
    "槽位名": {{
      "value": "提取的值",
      "confidence": 0.0-1.0,
      "source": "extracted|inferred|default"
    }}
  }},
  "missing_required": ["未提取到的必填槽位"],
  "ambiguous_slots": ["值不确定的槽位"]
}}
```

只返回 JSON："#,
            domain = domain,
            action = action,
            required_slots = required_slots.join("\n"),
            optional_slots = optional_slots.join("\n"),
            user_input = user_input
        )
    }
}

/// 槽位定义 Schema
#[derive(Debug, Clone)]
pub struct SlotSchema {
    pub domain: String,
    pub action: String,
    pub slots: Vec<SlotDefinition>,
}

/// 槽位定义
#[derive(Debug, Clone)]
pub struct SlotDefinition {
    pub name: String,
    pub description: String,
    pub required: bool,
    pub slot_type: String,
    pub default: Option<String>,
}

impl SlotSchema {
    /// 获取任务创建的槽位 Schema
    pub fn task_create() -> Self {
        Self {
            domain: "task".to_string(),
            action: "create".to_string(),
            slots: vec![
                SlotDefinition {
                    name: "title".to_string(),
                    description: "任务标题/内容".to_string(),
                    required: true,
                    slot_type: "string".to_string(),
                    default: None,
                },
                SlotDefinition {
                    name: "due_time".to_string(),
                    description: "截止时间（如：今天、明天 10:00、下周一）".to_string(),
                    required: false,
                    slot_type: "datetime".to_string(),
                    default: None,
                },
                SlotDefinition {
                    name: "reminder".to_string(),
                    description: "提醒时间（如：提前 10 分钟）".to_string(),
                    required: false,
                    slot_type: "duration".to_string(),
                    default: None,
                },
                SlotDefinition {
                    name: "priority".to_string(),
                    description: "优先级（高/中/低）".to_string(),
                    required: false,
                    slot_type: "enum".to_string(),
                    default: Some("中".to_string()),
                },
            ],
        }
    }

    /// 获取记录创建的槽位 Schema
    pub fn note_create() -> Self {
        Self {
            domain: "note".to_string(),
            action: "create".to_string(),
            slots: vec![
                SlotDefinition {
                    name: "content".to_string(),
                    description: "记录内容".to_string(),
                    required: true,
                    slot_type: "string".to_string(),
                    default: None,
                },
                SlotDefinition {
                    name: "type".to_string(),
                    description: "记录类型（想法/日记/知识/笔记）".to_string(),
                    required: false,
                    slot_type: "enum".to_string(),
                    default: Some("笔记".to_string()),
                },
                SlotDefinition {
                    name: "tags".to_string(),
                    description: "标签".to_string(),
                    required: false,
                    slot_type: "array".to_string(),
                    default: None,
                },
            ],
        }
    }

    /// 获取搜索的槽位 Schema
    pub fn search() -> Self {
        Self {
            domain: "search".to_string(),
            action: "query".to_string(),
            slots: vec![
                SlotDefinition {
                    name: "query".to_string(),
                    description: "搜索关键词".to_string(),
                    required: true,
                    slot_type: "string".to_string(),
                    default: None,
                },
                SlotDefinition {
                    name: "type".to_string(),
                    description: "搜索类型（任务/记录/全部）".to_string(),
                    required: false,
                    slot_type: "enum".to_string(),
                    default: Some("全部".to_string()),
                },
                SlotDefinition {
                    name: "time_range".to_string(),
                    description: "时间范围（如：最近一周）".to_string(),
                    required: false,
                    slot_type: "string".to_string(),
                    default: None,
                },
            ],
        }
    }

    /// 获取日历事件创建的槽位 Schema
    pub fn calendar_create() -> Self {
        Self {
            domain: "calendar".to_string(),
            action: "create".to_string(),
            slots: vec![
                SlotDefinition {
                    name: "title".to_string(),
                    description: "事件标题".to_string(),
                    required: true,
                    slot_type: "string".to_string(),
                    default: None,
                },
                SlotDefinition {
                    name: "start_time".to_string(),
                    description: "开始时间".to_string(),
                    required: true,
                    slot_type: "datetime".to_string(),
                    default: None,
                },
                SlotDefinition {
                    name: "end_time".to_string(),
                    description: "结束时间".to_string(),
                    required: false,
                    slot_type: "datetime".to_string(),
                    default: None,
                },
                SlotDefinition {
                    name: "location".to_string(),
                    description: "地点".to_string(),
                    required: false,
                    slot_type: "string".to_string(),
                    default: None,
                },
            ],
        }
    }

    /// 根据 domain 和 action 获取 Schema
    pub fn get(domain: &str, action: &str) -> Option<Self> {
        match (domain, action) {
            ("task", "create") => Some(Self::task_create()),
            ("note", "create") => Some(Self::note_create()),
            ("search", "query") => Some(Self::search()),
            ("calendar", "create") => Some(Self::calendar_create()),
            _ => None,
        }
    }
}

/// 澄清问题 Prompt 模板
pub struct ClarificationPrompt;

impl ClarificationPrompt {
    /// 生成澄清问题
    pub fn generate_domain_clarification(user_input: &str, candidates: &[(&str, f32)]) -> String {
        let options: Vec<_> = candidates
            .iter()
            .map(|(domain, conf)| {
                let label = Self::domain_label(domain);
                format!("- {}: {:.0}%", label, conf * 100.0)
            })
            .collect();

        format!(
            r#"用户输入可能有多种理解：

输入："{}"

可能的意图：
{}

请生成一个自然、简洁的澄清问题，帮助用户明确意图。
要求：
1. 问题要友好、不生硬
2. 给出 2-3 个选项供用户选择
3. 有一个合理的默认选项

只返回澄清问题文本，不要 JSON："#,
            user_input,
            options.join("\n")
        )
    }

    /// 生成槽位澄清问题
    pub fn generate_slot_clarification(
        user_input: &str,
        domain: &str,
        missing_slots: &[&str],
    ) -> String {
        let slot_desc: Vec<_> = missing_slots
            .iter()
            .map(|s| Self::slot_label(domain, s))
            .collect();

        format!(
            r#"用户想要执行操作，但缺少必要信息：

输入："{}"
领域：{}
缺少信息：{}

请生成一个自然的追问，获取缺少的信息。
要求：
1. 优先问最重要的信息
2. 可以提供默认值建议
3. 问题要简洁

只返回追问文本："#,
            user_input,
            Self::domain_label(domain),
            slot_desc.join("、")
        )
    }

    fn domain_label(domain: &str) -> &'static str {
        match domain {
            "task" => "创建任务",
            "note" => "记录笔记",
            "calendar" => "添加日程",
            "search" => "搜索",
            "chat" => "只是聊聊",
            _ => "其他",
        }
    }

    fn slot_label<'a>(domain: &str, slot: &'a str) -> &'a str {
        match (domain, slot) {
            ("task", "title") => "任务内容",
            ("task", "due_time") => "截止时间",
            ("task", "reminder") => "提醒时间",
            ("note", "content") => "记录内容",
            ("calendar", "title") => "事件名称",
            ("calendar", "start_time") => "开始时间",
            ("search", "query") => "搜索内容",
            _ => slot,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_intent_prompt() {
        let prompt = IntentClassifyPrompt::generate("一会跑步", None);
        assert!(prompt.contains("一会跑步"));
        assert!(prompt.contains("domain"));
        assert!(prompt.contains("is_statement"));
    }

    #[test]
    fn test_slot_schema() {
        let schema = SlotSchema::task_create();
        assert_eq!(schema.slots.len(), 4);
        assert!(schema.slots.iter().any(|s| s.name == "title" && s.required));
    }

    #[test]
    fn test_slot_extract_prompt() {
        let schema = SlotSchema::task_create();
        let prompt = SlotExtractPrompt::generate("创建任务 跑步", "task", "create", &schema);
        assert!(prompt.contains("跑步"));
        assert!(prompt.contains("title"));
    }
}


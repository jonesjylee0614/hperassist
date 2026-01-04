//! 参数校验器
//!
//! 使用 JSON Schema 校验 Skill 参数，并提供修复提示


use super::types::ValidationError;

/// 参数校验器
pub struct ArgumentValidator {
    /// 敏感字段列表（用于脱敏）
    sensitive_fields: Vec<String>,
}

impl ArgumentValidator {
    /// 创建新的校验器
    pub fn new() -> Self {
        Self {
            sensitive_fields: vec![
                "password".to_string(),
                "token".to_string(),
                "key".to_string(),
                "secret".to_string(),
                "credential".to_string(),
                "api_key".to_string(),
            ],
        }
    }

    /// 创建带自定义敏感字段的校验器
    pub fn with_sensitive_fields(sensitive_fields: Vec<String>) -> Self {
        Self { sensitive_fields }
    }

    /// 校验参数
    pub fn validate(
        &self,
        schema: &serde_json::Value,
        arguments: &serde_json::Value,
    ) -> Vec<ValidationError> {
        let mut errors = Vec::new();
        self.validate_value(schema, arguments, "", &mut errors);
        errors
    }

    /// 递归校验值
    fn validate_value(
        &self,
        schema: &serde_json::Value,
        value: &serde_json::Value,
        path: &str,
        errors: &mut Vec<ValidationError>,
    ) {
        // 获取 schema 类型
        let schema_type = schema.get("type").and_then(|t| t.as_str());

        match schema_type {
            Some("object") => self.validate_object(schema, value, path, errors),
            Some("array") => self.validate_array(schema, value, path, errors),
            Some("string") => self.validate_string(schema, value, path, errors),
            Some("integer") | Some("number") => self.validate_number(schema, value, path, errors),
            Some("boolean") => self.validate_boolean(value, path, errors),
            Some("null") => self.validate_null(value, path, errors),
            _ => {
                // 如果没有类型约束，尝试根据 schema 的其他属性进行校验
                if schema.get("properties").is_some() || schema.get("required").is_some() {
                    self.validate_object(schema, value, path, errors);
                }
            }
        }
    }

    fn validate_object(
        &self,
        schema: &serde_json::Value,
        value: &serde_json::Value,
        path: &str,
        errors: &mut Vec<ValidationError>,
    ) {
        if !value.is_object() {
            errors.push(ValidationError::new(
                path,
                "期望对象类型",
                "object",
                value_type_name(value),
            ));
            return;
        }

        let obj = value.as_object().unwrap();

        // 检查必需字段
        if let Some(required) = schema.get("required").and_then(|r| r.as_array()) {
            for req in required {
                if let Some(field_name) = req.as_str() {
                    if !obj.contains_key(field_name) {
                        let field_path = if path.is_empty() {
                            field_name.to_string()
                        } else {
                            format!("{}.{}", path, field_name)
                        };
                        errors.push(ValidationError::new(
                            &field_path,
                            "缺少必需字段",
                            "存在",
                            "不存在",
                        ));
                    }
                }
            }
        }

        // 检查属性
        if let Some(properties) = schema.get("properties").and_then(|p| p.as_object()) {
            for (key, val) in obj {
                if let Some(prop_schema) = properties.get(key) {
                    let prop_path = if path.is_empty() {
                        key.clone()
                    } else {
                        format!("{}.{}", path, key)
                    };
                    self.validate_value(prop_schema, val, &prop_path, errors);
                }
            }
        }

        // 检查额外属性
        if let Some(false) = schema.get("additionalProperties").and_then(|a| a.as_bool()) {
            if let Some(properties) = schema.get("properties").and_then(|p| p.as_object()) {
                for key in obj.keys() {
                    if !properties.contains_key(key) {
                        let prop_path = if path.is_empty() {
                            key.clone()
                        } else {
                            format!("{}.{}", path, key)
                        };
                        errors.push(ValidationError::new(
                            &prop_path,
                            "不允许的额外属性",
                            "不存在",
                            "存在",
                        ));
                    }
                }
            }
        }
    }

    fn validate_array(
        &self,
        schema: &serde_json::Value,
        value: &serde_json::Value,
        path: &str,
        errors: &mut Vec<ValidationError>,
    ) {
        if !value.is_array() {
            errors.push(ValidationError::new(
                path,
                "期望数组类型",
                "array",
                value_type_name(value),
            ));
            return;
        }

        let arr = value.as_array().unwrap();

        // 检查最小长度
        if let Some(min_items) = schema.get("minItems").and_then(|m| m.as_u64()) {
            if (arr.len() as u64) < min_items {
                errors.push(ValidationError::new(
                    path,
                    "数组长度不足",
                    &format!("至少 {} 项", min_items),
                    &format!("{} 项", arr.len()),
                ));
            }
        }

        // 检查最大长度
        if let Some(max_items) = schema.get("maxItems").and_then(|m| m.as_u64()) {
            if (arr.len() as u64) > max_items {
                errors.push(ValidationError::new(
                    path,
                    "数组长度超出",
                    &format!("最多 {} 项", max_items),
                    &format!("{} 项", arr.len()),
                ));
            }
        }

        // 检查每个元素
        if let Some(items_schema) = schema.get("items") {
            for (i, item) in arr.iter().enumerate() {
                let item_path = format!("{}[{}]", path, i);
                self.validate_value(items_schema, item, &item_path, errors);
            }
        }
    }

    fn validate_string(
        &self,
        schema: &serde_json::Value,
        value: &serde_json::Value,
        path: &str,
        errors: &mut Vec<ValidationError>,
    ) {
        if !value.is_string() {
            errors.push(ValidationError::new(
                path,
                "期望字符串类型",
                "string",
                value_type_name(value),
            ));
            return;
        }

        let s = value.as_str().unwrap();

        // 检查最小长度
        if let Some(min_length) = schema.get("minLength").and_then(|m| m.as_u64()) {
            if (s.len() as u64) < min_length {
                errors.push(ValidationError::new(
                    path,
                    "字符串长度不足",
                    &format!("至少 {} 字符", min_length),
                    &format!("{} 字符", s.len()),
                ));
            }
        }

        // 检查最大长度
        if let Some(max_length) = schema.get("maxLength").and_then(|m| m.as_u64()) {
            if (s.len() as u64) > max_length {
                errors.push(ValidationError::new(
                    path,
                    "字符串长度超出",
                    &format!("最多 {} 字符", max_length),
                    &format!("{} 字符", s.len()),
                ));
            }
        }

        // 检查枚举值
        if let Some(enum_values) = schema.get("enum").and_then(|e| e.as_array()) {
            let valid_values: Vec<&str> = enum_values
                .iter()
                .filter_map(|v| v.as_str())
                .collect();
            if !valid_values.contains(&s) {
                errors.push(ValidationError::new(
                    path,
                    "值不在允许的枚举范围内",
                    &valid_values.join(", "),
                    s,
                ));
            }
        }

        // 检查正则模式
        if let Some(pattern) = schema.get("pattern").and_then(|p| p.as_str()) {
            if let Ok(re) = regex::Regex::new(pattern) {
                if !re.is_match(s) {
                    errors.push(ValidationError::new(
                        path,
                        "字符串不匹配模式",
                        pattern,
                        s,
                    ));
                }
            }
        }

        // 检查格式
        if let Some(format) = schema.get("format").and_then(|f| f.as_str()) {
            match format {
                "email" => {
                    if !s.contains('@') {
                        errors.push(ValidationError::new(
                            path,
                            "无效的邮箱格式",
                            "email",
                            s,
                        ));
                    }
                }
                "date" => {
                    // 简单的日期格式检查 YYYY-MM-DD
                    if chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").is_err() {
                        errors.push(ValidationError::new(
                            path,
                            "无效的日期格式",
                            "YYYY-MM-DD",
                            s,
                        ));
                    }
                }
                "date-time" => {
                    if chrono::DateTime::parse_from_rfc3339(s).is_err() {
                        errors.push(ValidationError::new(
                            path,
                            "无效的日期时间格式",
                            "RFC3339",
                            s,
                        ));
                    }
                }
                "uri" | "url" => {
                    if !s.starts_with("http://") && !s.starts_with("https://") {
                        errors.push(ValidationError::new(
                            path,
                            "无效的 URL 格式",
                            "URL",
                            s,
                        ));
                    }
                }
                _ => {}
            }
        }
    }

    fn validate_number(
        &self,
        schema: &serde_json::Value,
        value: &serde_json::Value,
        path: &str,
        errors: &mut Vec<ValidationError>,
    ) {
        let num = match value {
            serde_json::Value::Number(n) => n.as_f64(),
            _ => {
                errors.push(ValidationError::new(
                    path,
                    "期望数字类型",
                    "number",
                    value_type_name(value),
                ));
                return;
            }
        };

        let num = match num {
            Some(n) => n,
            None => return,
        };

        // 检查整数类型
        if schema.get("type").and_then(|t| t.as_str()) == Some("integer") {
            if num.fract() != 0.0 {
                errors.push(ValidationError::new(
                    path,
                    "期望整数类型",
                    "integer",
                    "float",
                ));
            }
        }

        // 检查最小值
        if let Some(minimum) = schema.get("minimum").and_then(|m| m.as_f64()) {
            if num < minimum {
                errors.push(ValidationError::new(
                    path,
                    "数值小于最小值",
                    &format!(">= {}", minimum),
                    &num.to_string(),
                ));
            }
        }

        // 检查最大值
        if let Some(maximum) = schema.get("maximum").and_then(|m| m.as_f64()) {
            if num > maximum {
                errors.push(ValidationError::new(
                    path,
                    "数值大于最大值",
                    &format!("<= {}", maximum),
                    &num.to_string(),
                ));
            }
        }

        // 检查枚举值
        if let Some(enum_values) = schema.get("enum").and_then(|e| e.as_array()) {
            let valid = enum_values.iter().any(|v| {
                v.as_f64().map(|ev| (ev - num).abs() < f64::EPSILON).unwrap_or(false)
            });
            if !valid {
                let expected: Vec<String> = enum_values
                    .iter()
                    .filter_map(|v| v.as_f64().map(|n| n.to_string()))
                    .collect();
                errors.push(ValidationError::new(
                    path,
                    "值不在允许的枚举范围内",
                    &expected.join(", "),
                    &num.to_string(),
                ));
            }
        }
    }

    fn validate_boolean(
        &self,
        value: &serde_json::Value,
        path: &str,
        errors: &mut Vec<ValidationError>,
    ) {
        if !value.is_boolean() {
            errors.push(ValidationError::new(
                path,
                "期望布尔类型",
                "boolean",
                value_type_name(value),
            ));
        }
    }

    fn validate_null(
        &self,
        value: &serde_json::Value,
        path: &str,
        errors: &mut Vec<ValidationError>,
    ) {
        if !value.is_null() {
            errors.push(ValidationError::new(
                path,
                "期望 null 类型",
                "null",
                value_type_name(value),
            ));
        }
    }

    /// 生成修复提示
    pub fn generate_repair_prompt(
        &self,
        schema: &serde_json::Value,
        arguments: &serde_json::Value,
        errors: &[ValidationError],
    ) -> String {
        format!(
            r#"参数校验失败，请修复以下问题：

## 当前参数
```json
{}
```

## 校验错误
{}

## 参数 Schema
```json
{}
```

请返回修复后的参数（仅 JSON，无其他内容）：
"#,
            serde_json::to_string_pretty(arguments).unwrap_or_default(),
            errors
                .iter()
                .map(|e| format!("- {}", e))
                .collect::<Vec<_>>()
                .join("\n"),
            serde_json::to_string_pretty(schema).unwrap_or_default(),
        )
    }

    /// 脱敏参数（用于审计日志）
    pub fn redact_arguments(&self, arguments: &serde_json::Value) -> serde_json::Value {
        self.redact_value(arguments)
    }

    fn redact_value(&self, value: &serde_json::Value) -> serde_json::Value {
        match value {
            serde_json::Value::Object(obj) => {
                let mut redacted = serde_json::Map::new();
                for (key, val) in obj {
                    if self.is_sensitive_field(key) {
                        redacted.insert(key.clone(), serde_json::Value::String("[REDACTED]".to_string()));
                    } else {
                        redacted.insert(key.clone(), self.redact_value(val));
                    }
                }
                serde_json::Value::Object(redacted)
            }
            serde_json::Value::Array(arr) => {
                serde_json::Value::Array(arr.iter().map(|v| self.redact_value(v)).collect())
            }
            _ => value.clone(),
        }
    }

    fn is_sensitive_field(&self, field: &str) -> bool {
        let lower = field.to_lowercase();
        self.sensitive_fields.iter().any(|s| lower.contains(s))
    }

    /// 添加敏感字段
    pub fn add_sensitive_field(&mut self, field: impl Into<String>) {
        self.sensitive_fields.push(field.into());
    }
}

impl Default for ArgumentValidator {
    fn default() -> Self {
        Self::new()
    }
}

/// 获取值类型名称
fn value_type_name(value: &serde_json::Value) -> &'static str {
    match value {
        serde_json::Value::Null => "null",
        serde_json::Value::Bool(_) => "boolean",
        serde_json::Value::Number(_) => "number",
        serde_json::Value::String(_) => "string",
        serde_json::Value::Array(_) => "array",
        serde_json::Value::Object(_) => "object",
    }
}

// ============================================================================
// 测试
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validate_required_fields() {
        let validator = ArgumentValidator::new();
        let schema = serde_json::json!({
            "type": "object",
            "required": ["name", "age"],
            "properties": {
                "name": {"type": "string"},
                "age": {"type": "integer"}
            }
        });

        // 缺少必需字段
        let args = serde_json::json!({"name": "test"});
        let errors = validator.validate(&schema, &args);
        assert_eq!(errors.len(), 1);
        assert!(errors[0].path.contains("age"));

        // 所有字段都有
        let args = serde_json::json!({"name": "test", "age": 25});
        let errors = validator.validate(&schema, &args);
        assert!(errors.is_empty());
    }

    #[test]
    fn test_validate_string_constraints() {
        let validator = ArgumentValidator::new();
        let schema = serde_json::json!({
            "type": "object",
            "properties": {
                "query": {
                    "type": "string",
                    "minLength": 3,
                    "maxLength": 100
                }
            }
        });

        // 字符串太短
        let args = serde_json::json!({"query": "ab"});
        let errors = validator.validate(&schema, &args);
        assert_eq!(errors.len(), 1);

        // 字符串长度正确
        let args = serde_json::json!({"query": "test query"});
        let errors = validator.validate(&schema, &args);
        assert!(errors.is_empty());
    }

    #[test]
    fn test_validate_enum() {
        let validator = ArgumentValidator::new();
        let schema = serde_json::json!({
            "type": "object",
            "properties": {
                "status": {
                    "type": "string",
                    "enum": ["pending", "completed", "cancelled"]
                }
            }
        });

        // 无效的枚举值
        let args = serde_json::json!({"status": "invalid"});
        let errors = validator.validate(&schema, &args);
        assert_eq!(errors.len(), 1);

        // 有效的枚举值
        let args = serde_json::json!({"status": "pending"});
        let errors = validator.validate(&schema, &args);
        assert!(errors.is_empty());
    }

    #[test]
    fn test_validate_number_constraints() {
        let validator = ArgumentValidator::new();
        let schema = serde_json::json!({
            "type": "object",
            "properties": {
                "limit": {
                    "type": "integer",
                    "minimum": 1,
                    "maximum": 100
                }
            }
        });

        // 数值太小
        let args = serde_json::json!({"limit": 0});
        let errors = validator.validate(&schema, &args);
        assert_eq!(errors.len(), 1);

        // 数值太大
        let args = serde_json::json!({"limit": 200});
        let errors = validator.validate(&schema, &args);
        assert_eq!(errors.len(), 1);

        // 数值正确
        let args = serde_json::json!({"limit": 50});
        let errors = validator.validate(&schema, &args);
        assert!(errors.is_empty());
    }

    #[test]
    fn test_validate_array() {
        let validator = ArgumentValidator::new();
        let schema = serde_json::json!({
            "type": "object",
            "properties": {
                "tags": {
                    "type": "array",
                    "minItems": 1,
                    "items": {"type": "string"}
                }
            }
        });

        // 空数组
        let args = serde_json::json!({"tags": []});
        let errors = validator.validate(&schema, &args);
        assert_eq!(errors.len(), 1);

        // 有效数组
        let args = serde_json::json!({"tags": ["tag1", "tag2"]});
        let errors = validator.validate(&schema, &args);
        assert!(errors.is_empty());
    }

    #[test]
    fn test_redact_arguments() {
        let validator = ArgumentValidator::new();
        let args = serde_json::json!({
            "username": "test",
            "password": "secret123",
            "api_key": "key-xxx",
            "data": {
                "token": "token-yyy"
            }
        });

        let redacted = validator.redact_arguments(&args);
        
        assert_eq!(redacted["username"], "test");
        assert_eq!(redacted["password"], "[REDACTED]");
        assert_eq!(redacted["api_key"], "[REDACTED]");
        assert_eq!(redacted["data"]["token"], "[REDACTED]");
    }

    #[test]
    fn test_generate_repair_prompt() {
        let validator = ArgumentValidator::new();
        let schema = serde_json::json!({"type": "object", "required": ["name"]});
        let args = serde_json::json!({});
        let errors = vec![ValidationError::new("name", "缺少必需字段", "存在", "不存在")];

        let prompt = validator.generate_repair_prompt(&schema, &args, &errors);
        assert!(prompt.contains("缺少必需字段"));
        assert!(prompt.contains("name"));
    }
}


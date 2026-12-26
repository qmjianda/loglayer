//! JSON Lines 检测、字段路径解析与采样。

use serde_json::Value;
use std::collections::{BTreeMap, HashSet};

pub const MAX_SAMPLE_LINES: usize = 200;
pub const JSON_LINES_RATIO: f64 = 0.8;
pub const MAX_FIELD_PATHS: usize = 40;
pub const MAX_FIELD_DEPTH: usize = 4;
pub const MAX_FIELD_VALUES: usize = 5;
pub const MAX_FIELD_VALUE_LENGTH: usize = 80;

#[derive(Debug, Clone, Default)]
pub struct JsonLinesInfo {
    pub is_json_lines: bool,
    pub field_paths: Vec<String>,
    pub field_values: Vec<(String, Vec<String>)>,
}

pub fn parse_json_object(content: &str) -> Option<serde_json::Map<String, Value>> {
    let stripped = content.trim();
    if !stripped.starts_with('{') {
        return None;
    }
    match serde_json::from_str::<Value>(stripped) {
        Ok(Value::Object(map)) => Some(map),
        _ => None,
    }
}

pub fn resolve_field_ref<'a>(value: &'a Value, path: &str) -> Option<&'a Value> {
    if path.is_empty() {
        return None;
    }
    let segments: Vec<&str> = path.split('.').collect();
    let mut current = value;
    let mut index = 0usize;
    while index < segments.len() {
        match current {
            Value::Object(map) => {
                let mut matched: Option<(String, usize)> = None;
                for end in (index + 1..=segments.len()).rev() {
                    let key = segments[index..end].join(".");
                    if map.contains_key(&key) {
                        matched = Some((key, end));
                        break;
                    }
                }
                let (key, end) = matched?;
                current = map.get(&key)?;
                index = end;
            }
            Value::Array(items) => {
                let idx = segments[index].parse::<usize>().ok()?;
                current = items.get(idx)?;
                index += 1;
            }
            _ => return None,
        }
    }
    Some(current)
}

/// 按点路径取值；同一层优先匹配最长字面键前缀，数字段用于数组下标。
pub fn resolve_field(value: &Value, path: &str) -> (bool, Option<Value>) {
    match resolve_field_ref(value, path) {
        Some(v) => (true, Some(v.clone())),
        None => (false, None),
    }
}

fn collect_field_paths(
    value: &Value,
    prefix: &str,
    depth: usize,
    paths: &mut Vec<String>,
    seen: &mut HashSet<String>,
) {
    if paths.len() >= MAX_FIELD_PATHS {
        return;
    }
    match value {
        Value::Object(map) => {
            for (key, child) in map {
                if paths.len() >= MAX_FIELD_PATHS {
                    return;
                }
                if key.is_empty() {
                    continue;
                }
                let path = if prefix.is_empty() {
                    key.clone()
                } else {
                    format!("{prefix}.{key}")
                };
                if seen.insert(path.clone()) {
                    paths.push(path.clone());
                }
                if depth < MAX_FIELD_DEPTH {
                    collect_field_paths(child, &path, depth + 1, paths, seen);
                }
            }
        }
        Value::Array(items) => {
            if !items.is_empty() && depth <= MAX_FIELD_DEPTH {
                let path = if prefix.is_empty() {
                    "0".to_string()
                } else {
                    format!("{prefix}.0")
                };
                collect_field_paths(&items[0], &path, depth + 1, paths, seen);
            }
        }
        _ => {}
    }
}

fn format_field_value(value: &Value) -> Option<String> {
    match value {
        Value::Null => Some("null".to_string()),
        Value::Bool(b) => Some(if *b { "true" } else { "false" }.to_string()),
        Value::Number(n) => {
            if let Some(f) = n.as_f64() {
                if !f.is_finite() {
                    return None;
                }
            }
            Some(n.to_string())
        }
        Value::String(s) => {
            if s.is_empty() || s.chars().count() > MAX_FIELD_VALUE_LENGTH {
                None
            } else {
                Some(s.clone())
            }
        }
        _ => None,
    }
}

fn collect_field_values(
    objects: &[serde_json::Map<String, Value>],
    paths: &[String],
) -> Vec<(String, Vec<String>)> {
    let mut result = Vec::new();
    for path in paths {
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        for obj in objects {
            let value = Value::Object(obj.clone());
            if let Some(found) = resolve_field_ref(&value, path) {
                if let Some(text) = format_field_value(found) {
                    *counts.entry(text).or_default() += 1;
                }
            }
        }
        if !counts.is_empty() {
            let mut items: Vec<(String, usize)> = counts.into_iter().collect();
            items.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
            result.push((
                path.clone(),
                items.into_iter().take(MAX_FIELD_VALUES).map(|(v, _)| v).collect(),
            ));
        }
    }
    result
}

pub fn detect_json_lines(lines: impl IntoIterator<Item = String>) -> JsonLinesInfo {
    let mut sampled: Vec<String> = Vec::new();
    for line in lines {
        if line.trim().is_empty() {
            continue;
        }
        sampled.push(line);
        if sampled.len() >= MAX_SAMPLE_LINES {
            break;
        }
    }
    if sampled.is_empty() {
        return JsonLinesInfo::default();
    }
    let mut objects = Vec::new();
    let mut parsed_count = 0usize;
    for line in &sampled {
        if let Some(obj) = parse_json_object(line) {
            parsed_count += 1;
            objects.push(obj);
        }
    }
    if (parsed_count as f64) / (sampled.len() as f64) < JSON_LINES_RATIO {
        return JsonLinesInfo::default();
    }
    let mut paths = Vec::new();
    let mut seen = HashSet::new();
    for obj in &objects {
        let value = Value::Object(obj.clone());
        collect_field_paths(&value, "", 1, &mut paths, &mut seen);
        if paths.len() >= MAX_FIELD_PATHS {
            break;
        }
    }
    let field_values = collect_field_values(&objects, &paths);
    JsonLinesInfo { is_json_lines: true, field_paths: paths, field_values }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_nested_and_literal_dotted_keys() {
        let v: Value = serde_json::from_str(
            r#"{"k8s":{"pod":"p1"},"nested":{"a.b":2},"items":[{"id":1}]}"#,
        )
        .unwrap();
        assert_eq!(resolve_field_ref(&v, "k8s.pod").unwrap(), &Value::String("p1".into()));
        assert_eq!(resolve_field_ref(&v, "nested.a.b").unwrap(), &Value::Number(2.into()));
        assert_eq!(resolve_field_ref(&v, "items.0.id").unwrap(), &Value::Number(1.into()));
        assert!(resolve_field_ref(&v, "missing.x").is_none());
    }

    #[test]
    fn detects_json_lines() {
        let lines = vec![
            r#"{"a":1,"b":"x"}"#.to_string(),
            r#"{"a":2,"b":"y"}"#.to_string(),
            r#"{"a":3,"b":"x"}"#.to_string(),
            r#"{"a":4,"b":"z"}"#.to_string(),
        ];
        let info = detect_json_lines(lines);
        assert!(info.is_json_lines);
        assert!(info.field_paths.contains(&"a".to_string()));
        assert_eq!(
            info.field_values.iter().find(|(k, _)| k == "b").unwrap().1[0],
            "x"
        );
        let below = detect_json_lines(vec![
            r#"{"a":1}"#.to_string(),
            r#"{"a":2}"#.to_string(),
            r#"{"a":3}"#.to_string(),
            "plain".to_string(),
        ]);
        assert!(!below.is_json_lines);
    }
}

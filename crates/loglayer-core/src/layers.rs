//! 内置图层语义：过滤条件、搜索与显示替换（与既有内置行为对齐）。

use crate::bitmap::LineBitmap;
use crate::cancel::{CancelToken, ProgressCallback};
use crate::json_data::{parse_json_object, resolve_field_ref};
use crate::search::LineMatcher;
use crate::source::{CoreError, SourceFile};
use crate::time::{parse_datetime_text, parse_with_format};
use crate::time_index::{parse_time_for_filter, time_format_key, TimeSummaryMap};
use chrono::Duration;
use regex::{Regex, RegexBuilder};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use rayon::prelude::*;

/// 与 registry/旧 Component 默认值一致的图层缺省配置（仅当配置键缺失时生效，显式空值仍表示未启用）。
const DEFAULT_LEVELS: [&str; 6] = ["INFO", "WARN", "ERROR", "DEBUG", "TRACE", "FATAL"];
const DEFAULT_TIME_RANGE_PATTERN: &str = r"^(\d{4}-\d{2}-\d{2}\s+\d{2}:\d{2}:\d{2})";
const DEFAULT_TIME_RANGE_FORMAT: &str = "%Y-%m-%d %H:%M:%S";

#[derive(Debug, Clone)]
pub struct LayerSpec {
    pub id: String,
    pub kind: String,
    pub name: String,
    pub enabled: bool,
    pub config: Map<String, Value>,
}

pub fn parse_layers(value: &Value) -> Result<Vec<LayerSpec>, CoreError> {
    let Some(array) = value.as_array() else {
        return Err(CoreError::InvalidData("layers_json must be a JSON array".into()));
    };
    struct ParsedLayer {
        spec: LayerSpec,
        group_id: Option<String>,
        is_system_managed: bool,
    }
    let mut raw = Vec::with_capacity(array.len());
    for entry in array {
        let Some(obj) = entry.as_object() else {
            return Err(CoreError::InvalidData("layer entry must be an object".into()));
        };
        let kind = obj
            .get("type")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| CoreError::InvalidData("layer entry missing type".into()))?
            .to_string();
        let id = obj.get("id").and_then(Value::as_str).unwrap_or("").to_string();
        let name = obj.get("name").and_then(Value::as_str).unwrap_or("").to_string();
        let enabled = obj.get("enabled").and_then(Value::as_bool).unwrap_or(true);
        let config = obj
            .get("config")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        let group_id = obj
            .get("groupId")
            .and_then(Value::as_str)
            .filter(|parent| !parent.is_empty())
            .map(str::to_string);
        let is_system_managed = obj
            .get("isSystemManaged")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        raw.push(ParsedLayer {
            spec: LayerSpec { id, kind, name, enabled, config },
            group_id,
            is_system_managed,
        });
    }
    // 祖先文件夹链路任一禁用、祖先成环或系统托管图层均视为无效启用，
    // 避免脏数据/旧持久化中“祖先禁用而子层 enabled=true”仍参与管线。
    let by_id: std::collections::HashMap<&str, usize> = raw
        .iter()
        .enumerate()
        .filter(|(_, layer)| !layer.spec.id.is_empty())
        .map(|(index, layer)| (layer.spec.id.as_str(), index))
        .collect();
    fn effectively_enabled(
        index: usize,
        raw: &[ParsedLayer],
        by_id: &std::collections::HashMap<&str, usize>,
        depth: usize,
    ) -> bool {
        let layer = &raw[index];
        if !layer.spec.enabled || layer.is_system_managed || depth > 64 {
            return false;
        }
        let Some(parent_id) = layer.group_id.as_deref() else {
            return true;
        };
        match by_id.get(parent_id) {
            Some(&parent) => effectively_enabled(parent, raw, by_id, depth + 1),
            None => true,
        }
    }
    Ok(raw
        .iter()
        .enumerate()
        .map(|(index, layer)| {
            let mut spec = layer.spec.clone();
            spec.enabled = effectively_enabled(index, &raw, &by_id, 0);
            spec
        })
        .collect())
}

#[derive(Debug, Clone, Default)]
pub struct SearchConfig {
    pub query: String,
    pub regex: bool,
    pub case_sensitive: bool,
    pub whole_word: bool,
    pub mode: String,
    /// 是否搜索当前处于折叠状态的隐藏段（默认关闭）。
    pub include_hidden: bool,
}

pub fn parse_search_config(value: Option<&Value>) -> Result<Option<SearchConfig>, CoreError> {
    let Some(value) = value else { return Ok(None) };
    if value.is_null() {
        return Ok(None);
    }
    let Some(obj) = value.as_object() else {
        return Err(CoreError::InvalidData("search_json must be a JSON object or null".into()));
    };
    let query = match obj.get("query") {
        Some(Value::String(s)) => s.clone(),
        None => String::new(),
        _ => return Err(CoreError::InvalidData("search query must be a string".into())),
    };
    let get_bool = |name: &str| -> Result<bool, CoreError> {
        match obj.get(name) {
            None => Ok(false),
            Some(Value::Bool(b)) => Ok(*b),
            _ => Err(CoreError::InvalidData(format!("search {name} must be a boolean"))),
        }
    };
    let mode = match obj.get("mode") {
        None => "highlight".to_string(),
        Some(Value::String(s)) if s == "highlight" || s == "filter" => s.clone(),
        _ => return Err(CoreError::InvalidData("search mode must be highlight or filter".into())),
    };
    Ok(Some(SearchConfig {
        query,
        regex: get_bool("regex")?,
        case_sensitive: get_bool("caseSensitive")?,
        whole_word: get_bool("wholeWord")?,
        mode,
        include_hidden: get_bool("includeHidden")?,
    }))
}

fn str_field(config: &Map<String, Value>, key: &str) -> String {
    match config.get(key) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::Bool(b)) => b.to_string(),
        _ => String::new(),
    }
}

fn bool_field(config: &Map<String, Value>, key: &str, default: bool) -> bool {
    config.get(key).and_then(Value::as_bool).unwrap_or(default)
}

fn int_field(config: &Map<String, Value>, key: &str, default: i64) -> i64 {
    match config.get(key) {
        Some(Value::Number(n)) => n.as_i64().unwrap_or(default),
        Some(Value::String(s)) => s.trim().parse().unwrap_or(default),
        _ => default,
    }
}

/// 解析有限十进制浮点数：`NaN`/`±Infinity` 及溢出为无穷大的科学计数法（如 `1e999`）
/// 一律视为无效数值，供 JSON 字段数值比较、相对时间与渲染器共用，避免各入口解析漂移。
pub(crate) fn parse_finite_f64(text: &str) -> Option<f64> {
    text.trim()
        .parse::<f64>()
        .ok()
        .filter(|value| value.is_finite())
}

fn levels_from(config: &Map<String, Value>) -> Vec<String> {
    config
        .get("levels")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

#[derive(Debug)]
enum VisibilityCondition {
    Filter(LineMatcher),
    Level { regex: Option<Regex> },
    Range { start: i64, end: i64 },
    JsonField(JsonFieldCondition, bool), // condition, active
    TimeRangeCustom(TimeRangeCustomCondition),
    TimeRangeFilter(TimeRangeFilterCondition),
    RelativeTime(RelativeTimeCondition),
}

#[derive(Debug)]
struct JsonFieldCondition {
    field: String,
    operator: String,
    value: String,
    ignore_case: bool,
    regex: Option<Regex>,
    number: Option<f64>,
}

#[derive(Debug)]
struct TimeRangeCustomCondition {
    pattern: Regex,
    start: Option<chrono::NaiveDateTime>,
    end: Option<chrono::NaiveDateTime>,
    format: String,
    needs_group1: bool,
}

#[derive(Debug)]
struct TimeRangeFilterCondition {
    start: Option<chrono::NaiveDateTime>,
    end: Option<chrono::NaiveDateTime>,
    time_format: String,
    exclude_outside_range: bool,
}

#[derive(Debug)]
struct RelativeTimeCondition {
    cutoff: Option<chrono::NaiveDateTime>,
    exclude_older: bool,
}

/// 校验单层配置（不依赖源文件）；表现层类型直接允许。
pub fn validate_layer(layer: &LayerSpec) -> Result<(), CoreError> {
    match layer.kind.as_str() {
        "FILTER" => {
            let config = &layer.config;
            let query = str_field(config, "query");
            if query.is_empty() {
                return Ok(());
            }
            let regex = bool_field(config, "regex", false);
            let case_sensitive = bool_field(config, "caseSensitive", false);
            let whole_word = bool_field(config, "wholeWord", false);
            let invert = bool_field(config, "invert", false);
            LineMatcher::compile(&query, regex, case_sensitive, whole_word, invert)?;
            Ok(())
        }
        "JSON_FIELD" => {
            let config = &layer.config;
            let operator = str_field(config, "operator");
            if operator == "regex" {
                let value = str_field(config, "value");
                if !value.is_empty() {
                    Regex::new(&value)
                        .map_err(|error| CoreError::InvalidPattern(error.to_string()))?;
                }
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

fn compile_condition(layer: &LayerSpec, source: &SourceFile) -> Result<Option<VisibilityCondition>, CoreError> {
    if !layer.enabled {
        return Ok(None);
    }
    let c = &layer.config;
    match layer.kind.as_str() {
        "FILTER" => {
            let query = str_field(c, "query");
            if query.is_empty() {
                return Ok(None);
            }
            let regex = bool_field(c, "regex", false);
            let case_sensitive = bool_field(c, "caseSensitive", false);
            let whole_word = bool_field(c, "wholeWord", false);
            let invert = bool_field(c, "invert", false);
            let matcher = LineMatcher::compile(&query, regex, case_sensitive, whole_word, invert)?;
            Ok(Some(VisibilityCondition::Filter(matcher)))
        }
        "LEVEL" => {
            let levels: Vec<String> = match c.get("levels") {
                None => DEFAULT_LEVELS.iter().map(|level| (*level).to_string()).collect(),
                Some(_) => levels_from(c),
            };
            if levels.is_empty() {
                return Ok(Some(VisibilityCondition::Level { regex: None }));
            }
            let pattern = format!(
                r"\b(?:{})\b",
                levels
                    .iter()
                    .map(|l| regex::escape(l))
                    .collect::<Vec<_>>()
                    .join("|")
            );
            let regex = RegexBuilder::new(&pattern)
                .case_insensitive(true)
                .build()
                .ok();
            Ok(Some(VisibilityCondition::Level { regex }))
        }
        "RANGE" => {
            let start = int_field(c, "start", 1);
            let end = int_field(c, "end", 100);
            Ok(Some(VisibilityCondition::Range { start, end }))
        }
        "JSON_FIELD" => {
            let field = str_field(c, "field").trim().to_string();
            let raw_operator = str_field(c, "operator");
            let operator = if raw_operator.is_empty() {
                "equals".to_string()
            } else {
                raw_operator
            };
            let value = str_field(c, "value");
            let ignore_case = bool_field(c, "ignoreCase", false);
            let active = !field.is_empty()
                && matches!(
                    operator.as_str(),
                    "equals" | "contains" | "regex" | "exists" | "gt" | "lt"
                )
                && (operator == "exists" || !value.is_empty());
            if !active {
                return Ok(Some(VisibilityCondition::JsonField(
                    JsonFieldCondition {
                        field,
                        operator,
                        value,
                        ignore_case,
                        regex: None,
                        number: None,
                    },
                    false,
                )));
            }
            let mut cond = JsonFieldCondition {
                field,
                operator: operator.clone(),
                value: value.clone(),
                ignore_case,
                regex: None,
                number: None,
            };
            if operator == "regex" {
                cond.regex = Regex::new(&value).ok();
                if cond.regex.is_none() {
                    return Ok(Some(VisibilityCondition::JsonField(cond, false)));
                }
            } else if operator == "gt" || operator == "lt" {
                cond.number = parse_finite_f64(&value);
                if cond.number.is_none() {
                    return Ok(Some(VisibilityCondition::JsonField(cond, false)));
                }
            }
            Ok(Some(VisibilityCondition::JsonField(cond, true)))
        }
        "TIME_RANGE" => {
            let pattern = match c.get("pattern") {
                None => DEFAULT_TIME_RANGE_PATTERN.to_string(),
                Some(_) => str_field(c, "pattern"),
            };
            let format = match c.get("format") {
                None => DEFAULT_TIME_RANGE_FORMAT.to_string(),
                Some(_) => str_field(c, "format"),
            };
            let start_text = str_field(c, "start");
            let end_text = str_field(c, "end");
            let has_start = !start_text.trim().is_empty();
            let has_end = !end_text.trim().is_empty();
            if pattern.is_empty() || format.is_empty() || (!has_start && !has_end) {
                return Ok(None);
            }
            let pattern_re = Regex::new(&pattern)
                .map_err(|e| CoreError::InvalidPattern(e.to_string()))?;
            let start = if has_start {
                parse_with_format(&start_text, &format)
            } else {
                None
            };
            let end = if has_end {
                parse_with_format(&end_text, &format)
            } else {
                None
            };
            // 旧 TimeRangeMatcher 语义：任一边界解析失败则整体不做时间过滤，
            // 不得只按另一个有效边界裁剪结果。
            if (has_start && start.is_none()) || (has_end && end.is_none()) {
                return Ok(None);
            }
            if start.is_none() && end.is_none() {
                return Ok(Some(VisibilityCondition::TimeRangeCustom(TimeRangeCustomCondition {
                    pattern: pattern_re,
                    start: None,
                    end: None,
                    format,
                    needs_group1: false,
                })));
            }
            Ok(Some(VisibilityCondition::TimeRangeCustom(TimeRangeCustomCondition {
                pattern: pattern_re,
                start,
                end,
                format,
                needs_group1: true,
            })))
        }
        "TIME_RANGE_FILTER" => {
            let start_text = str_field(c, "start_time");
            let end_text = str_field(c, "end_time");
            if start_text.trim().is_empty() && end_text.trim().is_empty() {
                return Ok(None);
            }
            let time_format = str_field(c, "time_format");
            let exclude_outside_range = bool_field(c, "exclude_outside_range", true);
            let start = if start_text.trim().is_empty() { None } else { parse_datetime_text(&start_text) };
            let end = if end_text.trim().is_empty() { None } else { parse_datetime_text(&end_text) };
            Ok(Some(VisibilityCondition::TimeRangeFilter(TimeRangeFilterCondition {
                start,
                end,
                time_format,
                exclude_outside_range,
            })))
        }
        "RELATIVE_TIME_FILTER" => {
            // 非法配置整体 no-op：unit ∈ {minutes,hours,days}；value 为有限正数；anchor ∈ {now,latest}。
            // 缺省/Null 字段按前端默认处理（hours / 1 / now）。
            let anchor = match c.get("anchor") {
                None | Some(Value::Null) => "now".to_string(),
                Some(Value::String(value)) => value.clone(),
                _ => return Ok(None),
            };
            if anchor != "now" && anchor != "latest" {
                return Ok(None);
            }
            let unit = match c.get("unit") {
                None | Some(Value::Null) => "hours".to_string(),
                Some(Value::String(value)) => value.clone(),
                _ => return Ok(None),
            };
            if !matches!(unit.as_str(), "minutes" | "hours" | "days") {
                return Ok(None);
            }
            let value_text = match c.get("value") {
                None | Some(Value::Null) => "1".to_string(),
                Some(Value::String(value)) => value.trim().to_string(),
                Some(Value::Number(number)) => number.to_string(),
                _ => return Ok(None),
            };
            let Some(value) = parse_finite_f64(&value_text) else {
                return Ok(None);
            };
            if value <= 0.0 {
                return Ok(None);
            }
            let minutes = match unit.as_str() {
                "minutes" => value,
                "hours" => value * 60.0,
                "days" => value * 1440.0,
                _ => return Ok(None),
            };
            let milliseconds = minutes * 60_000.0;
            if !milliseconds.is_finite() || milliseconds > i64::MAX as f64 {
                return Ok(None);
            }
            let exclude_older = bool_field(c, "exclude_older", true);
            if !exclude_older {
                // 关闭「排除更早的日志」时保留全部行（旧行、新行与缺失时间戳行），无需计算 cutoff。
                return Ok(None);
            }
            let base = if anchor == "latest" {
                source.latest_timestamp()
            } else {
                Some(crate::time::now_utc_naive())
            };
            let Some(duration) = Duration::try_milliseconds(milliseconds as i64) else {
                return Ok(None);
            };
            let cutoff = match base {
                Some(base) => match base.checked_sub_signed(duration) {
                    Some(cutoff) => Some(cutoff),
                    // 换算后在 chrono 可表示日期范围之外：按越界配置 no-op，禁止 panic。
                    None => return Ok(None),
                },
                None => None,
            };
            Ok(Some(VisibilityCondition::RelativeTime(RelativeTimeCondition {
                cutoff,
                exclude_older,
            })))
        }
        _ => Ok(None),
    }
}

fn json_field_matches(cond: &JsonFieldCondition, active: bool, content: &str) -> bool {
    if !active {
        return true;
    }
    let Some(obj) = parse_json_object(content) else {
        return false;
    };
    let value = Value::Object(obj);
    let Some(found) = resolve_field_ref(&value, &cond.field) else {
        return false;
    };
    match cond.operator.as_str() {
        "exists" => true,
        "equals" => {
            let target = cond.value.as_str();
            match found {
                Value::String(s) => {
                    if cond.ignore_case {
                        s.to_lowercase() == target.to_lowercase()
                    } else {
                        s == target
                    }
                }
                Value::Bool(b) => (*b && target.eq_ignore_ascii_case("true"))
                    || (!*b && target.eq_ignore_ascii_case("false")),
                Value::Null => target.eq_ignore_ascii_case("null"),
                Value::Number(n) => n
                    .as_f64()
                    .zip(parse_finite_f64(target))
                    .map(|(a, b)| a == b)
                    .unwrap_or(false),
                _ => false,
            }
        }
        "contains" => match found {
            Value::String(s) => {
                let target = cond.value.as_str();
                if cond.ignore_case {
                    s.to_lowercase().contains(&target.to_lowercase())
                } else {
                    s.contains(target)
                }
            }
            _ => false,
        },
        "regex" => match (found, &cond.regex) {
            (Value::String(s), Some(re)) => re.is_match(s),
            _ => false,
        },
        "gt" | "lt" => match (found, cond.number) {
            (Value::Number(n), Some(threshold)) => n
                .as_f64()
                .map(|v| if cond.operator == "gt" { v > threshold } else { v < threshold })
                .unwrap_or(false),
            _ => false,
        },
        _ => false,
    }
}

fn custom_time_matches(cond: &TimeRangeCustomCondition, content: &str) -> bool {
    if cond.start.is_none() && cond.end.is_none() {
        return true;
    }
    let Some(caps) = cond.pattern.captures(content) else {
        return false;
    };
    let text = caps
        .get(1)
        .or_else(|| caps.get(0))
        .map(|m| m.as_str())
        .unwrap_or("");
    let Some(ts) = parse_with_format(text, &cond.format) else {
        return false;
    };
    let _ = cond.needs_group1;
    cond.start.map(|s| ts >= s).unwrap_or(true) && cond.end.map(|e| ts <= e).unwrap_or(true)
}

fn time_filter_matches(cond: &TimeRangeFilterCondition, content: &str) -> bool {
    if cond.start.is_none() && cond.end.is_none() {
        return true;
    }
    let ts = parse_time_for_filter(content, &cond.time_format);
    let Some(ts) = ts else {
        return !cond.exclude_outside_range;
    };
    cond.start.map(|s| ts >= s).unwrap_or(true) && cond.end.map(|e| ts <= e).unwrap_or(true)
}

/// 当前启用的 TIME_RANGE_FILTER 需要哪些块时间摘要格式（"auto"/"unix"）。
pub fn required_time_summary_formats(layers: &[LayerSpec]) -> Vec<&'static str> {
    let mut formats = BTreeSet::new();
    for layer in layers {
        if !layer.enabled || layer.kind != "TIME_RANGE_FILTER" {
            continue;
        }
        let start = str_field(&layer.config, "start_time");
        let end = str_field(&layer.config, "end_time");
        if start.trim().is_empty() && end.trim().is_empty() {
            continue;
        }
        formats.insert(time_format_key(&str_field(&layer.config, "time_format")));
    }
    formats.into_iter().collect()
}

fn relative_matches(cond: &RelativeTimeCondition, content: &str) -> bool {
    // exclude_older=false 语义为不过滤任何行（含新行/旧行/缺失时间戳行）。
    if !cond.exclude_older {
        return true;
    }
    let Some(cutoff) = cond.cutoff else {
        return true;
    };
    match parse_time_for_filter(content, "auto") {
        Some(ts) => ts >= cutoff,
        None => false,
    }
}

fn eval_condition(cond: &VisibilityCondition, content: &str, line_number: i64) -> bool {
    match cond {
        VisibilityCondition::Filter(m) => m.matches_text(content),
        VisibilityCondition::Level { regex } => {
            regex.as_ref().map(|re| re.is_match(content)).unwrap_or(false)
        }
        VisibilityCondition::Range { start, end } => line_number >= *start && line_number <= *end,
        VisibilityCondition::JsonField(cond, active) => json_field_matches(cond, *active, content),
        VisibilityCondition::TimeRangeCustom(cond) => custom_time_matches(cond, content),
        VisibilityCondition::TimeRangeFilter(cond) => time_filter_matches(cond, content),
        VisibilityCondition::RelativeTime(cond) => relative_matches(cond, content),
    }
}

/// 计算过滤条件（AND）下的基础可见物理行位图；没有任何过滤条件返回 None 表示全可见。
/// `from_line` 用于追加增量：只重算 >= from_line 的后缀，结果位图 universe 仍为全文件行数。
pub fn compute_base_visible_bitmap(
    source: &SourceFile,
    layers: &[LayerSpec],
    from_line: u64,
    cancel: Option<&CancelToken>,
) -> Result<Option<LineBitmap>, CoreError> {
    compute_base_visible_bitmap_with_summaries(source, layers, from_line, cancel, None)
}

/// 带块级时间摘要的扫描：若任意时间条件可证明某块无命中，则跳过该块的行解码/解析。
pub fn compute_base_visible_bitmap_with_summaries(
    source: &SourceFile,
    layers: &[LayerSpec],
    from_line: u64,
    cancel: Option<&CancelToken>,
    time_summaries: Option<&TimeSummaryMap>,
) -> Result<Option<LineBitmap>, CoreError> {
    compute_base_visible_bitmap_observed(
        source,
        layers,
        from_line,
        cancel,
        time_summaries,
        None,
    )
}

pub fn compute_base_visible_bitmap_with_summaries_and_progress(
    source: &SourceFile,
    layers: &[LayerSpec],
    from_line: u64,
    cancel: Option<&CancelToken>,
    time_summaries: Option<&TimeSummaryMap>,
    progress: Option<ProgressCallback<'_>>,
) -> Result<Option<LineBitmap>, CoreError> {
    compute_base_visible_bitmap_observed(
        source,
        layers,
        from_line,
        cancel,
        time_summaries,
        progress,
    )
}

enum ReplacementPart {
    Literal(String),
    Group(String),
}

fn parse_replacement_parts(template: &str) -> Vec<ReplacementPart> {
    fn flush(parts: &mut Vec<ReplacementPart>, literal: &mut String) {
        if !literal.is_empty() {
            parts.push(ReplacementPart::Literal(std::mem::take(literal)));
        }
    }
    let chars: Vec<char> = template.chars().collect();
    let mut parts = Vec::new();
    let mut literal = String::new();
    let mut i = 0usize;
    while i < chars.len() {
        let ch = chars[i];
        if ch == '$' {
            if i + 1 < chars.len() && chars[i + 1] == '$' {
                literal.push('$');
                i += 2;
                continue;
            }
            if i + 1 < chars.len() && chars[i + 1] == '{' {
                if let Some(rel_end) = chars[i + 2..].iter().position(|&c| c == '}') {
                    let name: String = chars[i + 2..i + 2 + rel_end].iter().collect();
                    if !name.is_empty()
                        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                    {
                        flush(&mut parts, &mut literal);
                        parts.push(ReplacementPart::Group(name));
                        i += 2 + rel_end + 1;
                        continue;
                    }
                }
                literal.push('$');
                i += 1;
                continue;
            }
            if i + 1 < chars.len() && chars[i + 1].is_ascii_digit() {
                let start = i + 1;
                let mut end = start;
                while end < chars.len() && chars[end].is_ascii_digit() {
                    end += 1;
                }
                flush(&mut parts, &mut literal);
                parts.push(ReplacementPart::Group(
                    chars[start..end].iter().collect(),
                ));
                i = end;
                continue;
            }
            literal.push('$');
            i += 1;
            continue;
        }
        if ch == '\\' && i + 1 < chars.len() {
            let next = chars[i + 1];
            if next == '\\' {
                literal.push('\\');
                i += 2;
                continue;
            }
            if next == 'g' && i + 2 < chars.len() && chars[i + 2] == '<' {
                if let Some(rel_end) = chars[i + 3..].iter().position(|&c| c == '>') {
                    let name: String = chars[i + 3..i + 3 + rel_end].iter().collect();
                    if !name.is_empty()
                        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                    {
                        flush(&mut parts, &mut literal);
                        parts.push(ReplacementPart::Group(name));
                        i += 3 + rel_end + 1;
                        continue;
                    }
                }
            }
            if next.is_ascii_digit() && next != '0' {
                let start = i + 1;
                let mut end = start;
                while end < chars.len() && chars[end].is_ascii_digit() {
                    end += 1;
                }
                flush(&mut parts, &mut literal);
                parts.push(ReplacementPart::Group(
                    chars[start..end].iter().collect(),
                ));
                i = end;
                continue;
            }
            literal.push('\\');
            i += 1;
            continue;
        }
        literal.push(ch);
        i += 1;
    }
    flush(&mut parts, &mut literal);
    parts
}

/// 把 `$1`/`${1}`/`$0`/`$$` 与 Python `\1`/`\g<1>` 统一规范化为 Rust regex 替换语法；
/// 引用不存在的捕获组时返回 None（旧行为为原样返回不替换）。
fn normalize_replacement(template: &str, regex: &Regex) -> Option<String> {
    let mut out = String::new();
    for part in parse_replacement_parts(template) {
        match part {
            ReplacementPart::Literal(text) => {
                for ch in text.chars() {
                    if ch == '$' {
                        out.push_str("$$");
                    } else {
                        out.push(ch);
                    }
                }
            }
            ReplacementPart::Group(name) => {
                let exists = if name.chars().all(|c| c.is_ascii_digit()) {
                    name.parse::<usize>()
                        .ok()
                        .filter(|&index| index < regex.captures_len())
                        .is_some()
                } else {
                    regex.capture_names().flatten().any(|candidate| candidate == name)
                };
                if !exists {
                    return None;
                }
                out.push_str("${");
                out.push_str(&name);
                out.push('}');
            }
        }
    }
    Some(out)
}

struct CompiledTransform {
    regex: Option<Regex>,
    replacement: String,
    /// 整词匹配在替换时按统一 Unicode 词边界判断，而非在正则中包裹 `\b`。
    whole_word: bool,
    /// 整词 + 正则模式：整体边界包装正则与位移后的替换模板（丢弃边界前缀时保留原文）。
    whole_wrapper: Option<(Regex, String)>,
}

/// 将规范化替换模板中的数字捕获组引用整体后移 1（包装正则的组 1 为原始匹配）。
fn shift_replacement_groups(template: &str) -> String {
    let mut out = String::with_capacity(template.len() + 8);
    let mut chars = template.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch != '$' {
            out.push(ch);
            continue;
        }
        if chars.peek() == Some(&'$') {
            chars.next();
            out.push_str("$$");
            continue;
        }
        if chars.peek() == Some(&'{') {
            chars.next();
            let mut name = String::new();
            let mut closed = false;
            for next in chars.by_ref() {
                if next == '}' {
                    closed = true;
                    break;
                }
                name.push(next);
            }
            if closed {
                if name.chars().all(|c| c.is_ascii_digit()) {
                    if let Ok(index) = name.parse::<usize>() {
                        out.push_str(&format!("${{{}}}", index + 1));
                        continue;
                    }
                }
                out.push_str("${");
                out.push_str(&name);
                out.push('}');
                continue;
            }
            out.push_str("${");
            out.push_str(&name);
            continue;
        }
        out.push('$');
    }
    out
}

fn replace_whole_wrapper(content: &str, wrapper: &Regex, template: &str) -> String {
    let mut out = String::with_capacity(content.len());
    let mut copy_from = 0usize;
    let mut search_from = 0usize;
    while search_from <= content.len() {
        let Some(caps) = wrapper.captures_at(content, search_from) else {
            break;
        };
        let Some(base) = caps.get(1) else {
            break;
        };
        out.push_str(&content[copy_from..base.start()]);
        caps.expand(template, &mut out);
        copy_from = base.end();
        let next = if base.end() > search_from {
            base.end()
        } else {
            let mut next = base.end();
            if next < content.len() {
                next += content[next..]
                    .chars()
                    .next()
                    .map(char::len_utf8)
                    .unwrap_or(1);
            } else {
                next += 1;
            }
            next
        };
        if next <= search_from || next > content.len() {
            break;
        }
        search_from = next;
    }
    out.push_str(&content[copy_from..]);
    out
}

impl CompiledTransform {
    fn compile(layer: &LayerSpec) -> Option<Self> {
        if !layer.enabled {
            return None;
        }
        let mut wrapper_source: Option<(String, bool)> = None;
        let (pattern_regex, template, whole_word) = if layer.kind == "TRANSFORM" || layer.kind == "REPLACE" {
            let find = str_field(&layer.config, "find");
            if find.is_empty() {
                return None;
            }
            let regex_mode = bool_field(&layer.config, "regex", false);
            let pattern = if regex_mode {
                find
            } else {
                regex::escape(&find)
            };
            let whole_word = bool_field(&layer.config, "wholeWord", false);
            let case_insensitive = !bool_field(&layer.config, "caseSensitive", false);
            let regex = RegexBuilder::new(&pattern)
                .case_insensitive(case_insensitive)
                .build()
                .ok()?;
            if regex_mode && whole_word {
                wrapper_source = Some((pattern.clone(), case_insensitive));
            }
            (regex, str_field(&layer.config, "replace"), whole_word)
        } else if layer.kind == "demo.basics:anonymize" {
            let regex = Regex::new(r"\b\d{1,3}(?:\.\d{1,3}){3}\b").ok()?;
            (regex, "[MASKED]".into(), false)
        } else {
            return None;
        };
        let replacement = normalize_replacement(&template, &pattern_regex)?;
        let whole_wrapper = wrapper_source.and_then(|(pattern, case_insensitive)| {
            crate::search::compile_whole_word_wrapper(&pattern, case_insensitive)
                .map(|wrapper| (wrapper, shift_replacement_groups(&replacement)))
        });
        Some(Self {
            regex: Some(pattern_regex),
            replacement,
            whole_word,
            whole_wrapper,
        })
    }

    fn apply(&self, content: &str) -> String {
        if let Some((wrapper, template)) = &self.whole_wrapper {
            return replace_whole_wrapper(content, wrapper, template);
        }
        match &self.regex {
            Some(regex) if self.whole_word => regex
                .replace_all(content, |caps: &regex::Captures<'_>| {
                    let Some(matched) = caps.get(0) else {
                        return String::new();
                    };
                    if crate::search::word_boundary_ok(content, matched.start(), matched.end()) {
                        let mut replaced = String::new();
                        caps.expand(&self.replacement, &mut replaced);
                        replaced
                    } else {
                        matched.as_str().to_string()
                    }
                })
                .into_owned(),
            Some(regex) => regex.replace_all(content, self.replacement.as_str()).into_owned(),
            None => content.to_string(),
        }
    }
}

/// 视图级不可变预编译变换计划：按图层顺序一次性编译 TRANSFORM/REPLACE/匿名化，
/// 逐行应用只做替换，不再重复编译正则/规范化模板。
pub struct TransformPlan {
    transforms: Vec<CompiledTransform>,
}

impl TransformPlan {
    pub fn compile(layers: &[LayerSpec]) -> Self {
        #[cfg(test)]
        test_hook::on_transform_plan_compile();
        let transforms = layers
            .iter()
            .filter_map(CompiledTransform::compile)
            .collect();
        Self { transforms }
    }

    pub fn is_empty(&self) -> bool {
        self.transforms.is_empty()
    }

    pub fn apply(&self, content: &str) -> String {
        let mut current = content.to_string();
        for transform in &self.transforms {
            current = transform.apply(&current);
        }
        current
    }
}

enum OrderedStep {
    Transform(CompiledTransform),
    Condition(VisibilityCondition),
}

fn ordered_line_visible(steps: &[OrderedStep], content: &str, line_number: i64) -> bool {
    let mut current: std::borrow::Cow<'_, str> = std::borrow::Cow::Borrowed(content);
    for step in steps {
        match step {
            OrderedStep::Transform(transform) => {
                current = std::borrow::Cow::Owned(transform.apply(&current));
            }
            OrderedStep::Condition(condition) => {
                if !eval_condition(condition, &current, line_number) {
                    return false;
                }
            }
        }
    }
    true
}

/// 存在「TRANSFORM 在前、过滤条件在后」时按图层顺序逐行执行变换与判定。
fn compute_ordered_visible_bitmap(
    source: &SourceFile,
    steps: &[OrderedStep],
    from_line: u64,
    cancel: Option<&CancelToken>,
    progress: Option<ProgressCallback<'_>>,
) -> Result<Option<LineBitmap>, CoreError> {
    if let Some(token) = cancel {
        token.check()?;
    }
    let universe = source.line_count();
    let start_line = from_line.min(universe);
    let lb = source.index.line_break;
    let ranges = source.chunk_ranges_from(start_line);
    let total_chunks = ranges.len().max(1) as f32;
    let completed = std::sync::atomic::AtomicUsize::new(0);
    let per_chunk: Result<Vec<(u64, Vec<u64>)>, CoreError> = crate::parallel::install(|| {
        ranges
            .par_iter()
            .map(|range| {
                if let Some(token) = cancel {
                    token.check()?;
                }
                let chunk_lines = range.line_end.saturating_sub(range.line_start);
                let mut words = vec![0u64; (chunk_lines as usize).div_ceil(64)];
                let mut visited = 0usize;
                for (idx, raw) in SourceFile::chunk_iter(range.bytes, range.line_start, lb) {
                    if let Some(token) = cancel {
                        if visited % 4096 == 0 && idx >= start_line {
                            token.check()?;
                        }
                    }
                    visited += 1;
                    if idx < start_line {
                        continue;
                    }
                    let content = source.decode_cow(raw);
                    if ordered_line_visible(steps, &content, idx as i64 + 1) {
                        let local = (idx - range.line_start) as usize;
                        words[local / 64] |= 1u64 << (local % 64);
                    }
                }
                let done = completed.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
                if let Some(callback) = progress {
                    callback((done as f32 / total_chunks).min(1.0));
                }
                Ok((range.line_start, words))
            })
            .collect()
    });
    let chunks = per_chunk?;
    if let Some(token) = cancel {
        token.check()?;
    }
    Ok(Some(LineBitmap::from_chunk_bits(universe, chunks)))
}

fn compute_base_visible_bitmap_observed(
    source: &SourceFile,
    layers: &[LayerSpec],
    from_line: u64,
    cancel: Option<&CancelToken>,
    time_summaries: Option<&TimeSummaryMap>,
    progress: Option<ProgressCallback<'_>>,
) -> Result<Option<LineBitmap>, CoreError> {
    let mut steps: Vec<OrderedStep> = Vec::new();
    let mut ordered_needed = false;
    let mut seen_transform = false;
    for layer in layers {
        if let Some(transform) = CompiledTransform::compile(layer) {
            seen_transform = true;
            steps.push(OrderedStep::Transform(transform));
            continue;
        }
        if let Some(condition) = compile_condition(layer, source)? {
            if seen_transform {
                ordered_needed = true;
            }
            steps.push(OrderedStep::Condition(condition));
        }
    }
    if ordered_needed {
        return compute_ordered_visible_bitmap(source, &steps, from_line, cancel, progress);
    }
    let conditions: Vec<VisibilityCondition> = steps
        .into_iter()
        .filter_map(|step| match step {
            OrderedStep::Condition(condition) => Some(condition),
            OrderedStep::Transform(_) => None,
        })
        .collect();
    if conditions.is_empty() {
        return Ok(None);
    }
    if let Some(token) = cancel {
        token.check()?;
    }
    let universe = source.line_count();
    let start_line = from_line.min(universe);
    let lb = source.index.line_break;
    let ranges = source.chunk_ranges_from(start_line);
    let skip_chunks: Vec<bool> = if let Some(summary_map) = time_summaries {
        ranges
            .iter()
            .map(|range| {
                conditions.iter().any(|cond| match cond {
                    VisibilityCondition::TimeRangeFilter(tc) => summary_map
                        .get(time_format_key(&tc.time_format))
                        .and_then(|blocks| {
                            blocks
                                .iter()
                                .find(|block| block.line_start == range.line_start)
                        })
                        .map(|block| {
                            block.range_impossible(
                                tc.start,
                                tc.end,
                                tc.exclude_outside_range,
                            )
                        })
                        .unwrap_or(false),
                    _ => false,
                })
            })
            .collect()
    } else {
        vec![false; ranges.len()]
    };
    let total_chunks = ranges.len().max(1) as f32;
    let completed = std::sync::atomic::AtomicUsize::new(0);
    let per_chunk: Result<Vec<(u64, Vec<u64>)>, CoreError> = crate::parallel::install(|| {
        ranges
        .par_iter()
        .enumerate()
        .map(|(chunk_index, range)| {
            if let Some(token) = cancel {
                token.check()?;
            }
            let chunk_lines = range.line_end.saturating_sub(range.line_start);
            let mut words = vec![0u64; (chunk_lines as usize).div_ceil(64)];
            if skip_chunks[chunk_index] {
                let done = completed.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
                if let Some(callback) = progress {
                    callback((done as f32 / total_chunks).min(1.0));
                }
                return Ok((range.line_start, words));
            }
            let mut visited = 0usize;
            for (idx, raw) in SourceFile::chunk_iter(range.bytes, range.line_start, lb) {
                if let Some(token) = cancel {
                    if visited % 4096 == 0 && idx >= start_line {
                        token.check()?;
                    }
                }
                visited += 1;
                if idx < start_line {
                    continue;
                }
                let line_number = idx as i64 + 1;
                let content = source.decode_cow(raw);
                if conditions
                    .iter()
                    .all(|c| eval_condition(c, &content, line_number))
                {
                    let local = (idx - range.line_start) as usize;
                    words[local / 64] |= 1u64 << (local % 64);
                }
            }
            let done = completed.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
            if let Some(callback) = progress {
                callback((done as f32 / total_chunks).min(1.0));
            }
            Ok((range.line_start, words))
        })
        .collect()
    });
    let chunks = per_chunk?;
    if let Some(token) = cancel {
        token.check()?;
    }
    Ok(Some(LineBitmap::from_chunk_bits(universe, chunks)))
}

/// 兼容辅助：一次性返回升序物理行号。
pub fn compute_base_visible(
    source: &SourceFile,
    layers: &[LayerSpec],
) -> Result<Option<Vec<u64>>, CoreError> {
    Ok(compute_base_visible_bitmap(source, layers, 0, None)?.map(|bitmap| bitmap.to_vec()))
}

pub fn has_filter_layers(layers: &[LayerSpec]) -> bool {
    layers.iter().any(|l| {
        l.enabled
            && matches!(
                l.kind.as_str(),
                "FILTER"
                    | "LEVEL"
                    | "RANGE"
                    | "JSON_FIELD"
                    | "TIME_RANGE"
                    | "TIME_RANGE_FILTER"
                    | "RELATIVE_TIME_FILTER"
            )
    })
}

pub fn compute_search_matches_from(
    source: &SourceFile,
    search: &SearchConfig,
    from_line: u64,
    cancel: Option<&CancelToken>,
) -> Result<LineBitmap, CoreError> {
    compute_search_matches_from_with_progress(source, search, from_line, cancel, None)
}

pub fn compute_search_matches_from_with_progress(
    source: &SourceFile,
    search: &SearchConfig,
    from_line: u64,
    cancel: Option<&CancelToken>,
    progress: Option<ProgressCallback<'_>>,
) -> Result<LineBitmap, CoreError> {
    if search.query.is_empty() {
        return Ok(LineBitmap::empty(source.line_count()));
    }
    let matcher = LineMatcher::compile(
        &search.query,
        search.regex,
        search.case_sensitive,
        search.whole_word,
        false,
    )?;
    crate::search::search_lines_bitmap_with_progress(source, &matcher, from_line, cancel, progress)
}

pub fn compute_search_matches_bitmap(
    source: &SourceFile,
    search: Option<&SearchConfig>,
    cancel: Option<&CancelToken>,
) -> Result<LineBitmap, CoreError> {
    match search {
        Some(cfg) if !cfg.query.is_empty() => compute_search_matches_from(source, cfg, 0, cancel),
        _ => Ok(LineBitmap::empty(source.line_count())),
    }
}

pub fn compute_search_matches(
    source: &SourceFile,
    search: &SearchConfig,
) -> Result<Vec<u64>, CoreError> {
    Ok(compute_search_matches_from(source, search, 0, None)?.to_vec())
}

pub fn transform_content(content: &str, layers: &[LayerSpec]) -> String {
    TransformPlan::compile(layers).apply(content)
}

/// 测试/服务端辅助：按可见索引取窗口（None = 物理索引窗口）。
pub fn visible_physical(
    visible: Option<&[u64]>,
    total_lines: u64,
    start_visual: u64,
    count: usize,
) -> Vec<Option<(u64, u64)>> {
    let mut out = Vec::with_capacity(count);
    if let Some(indices) = visible {
        for offset in 0..count {
            let visual = start_visual + offset as u64;
            match indices.get(visual as usize) {
                Some(&physical) if physical < total_lines => out.push(Some((visual, physical))),
                _ => out.push(None),
            }
        }
    } else {
        for offset in 0..count {
            let visual = start_visual + offset as u64;
            if visual < total_lines {
                out.push(Some((visual, visual)));
            } else {
                out.push(None);
            }
        }
    }
    out
}

/// 诊断/API 用的 layer -> stats 占位（保持结果结构，不改变可见性语义）。
pub fn layer_stats_map(layers: &[LayerSpec]) -> BTreeMap<String, (u64, Vec<u64>)> {
    let mut map = BTreeMap::new();
    for layer in layers {
        if !layer.enabled || layer.id.is_empty() {
            continue;
        }
        if matches!(layer.kind.as_str(), "FILTER" | "LEVEL" | "JSON_FIELD" | "HIGHLIGHT") {
            map.insert(layer.id.clone(), (0, Vec::new()));
        }
    }
    map
}

/// 单次扫描统计日志级别：每行只计入最高优先级级别（FATAL > ERROR > WARN > INFO > DEBUG > TRACE），
/// 识别大小写不敏感，仅按词边界匹配级别 token。
pub fn count_log_levels(source: &SourceFile) -> BTreeMap<String, u64> {
    const LEVELS: [&str; 6] = ["FATAL", "ERROR", "WARN", "INFO", "DEBUG", "TRACE"];
    let mut counts: BTreeMap<String, u64> = LEVELS.iter().map(|l| (l.to_string(), 0)).collect();
    let Ok(regex) = RegexBuilder::new(r"\b(FATAL|ERROR|WARN|INFO|DEBUG|TRACE)\b")
        .case_insensitive(true)
        .build()
    else {
        return counts;
    };
    for (_, bytes) in source.raw_lines() {
        let text = source.decode_cow(bytes);
        let mut best: Option<usize> = None;
        for caps in regex.captures_iter(text.as_ref()) {
            let token = caps.get(1).map(|m| m.as_str()).unwrap_or_default();
            if let Some(rank) = LEVELS
                .iter()
                .position(|level| token.eq_ignore_ascii_case(level))
            {
                if best.map(|current| rank < current).unwrap_or(true) {
                    best = Some(rank);
                    if rank == 0 {
                        break;
                    }
                }
            }
        }
        if let Some(rank) = best {
            if let Some(count) = counts.get_mut(LEVELS[rank]) {
                *count += 1;
            }
        }
    }
    counts
}

#[cfg(test)]
pub(crate) mod test_hook {
    use std::cell::Cell;

    thread_local! {
        static TRANSFORM_PLAN_COMPILES: Cell<usize> = const { Cell::new(0) };
    }

    pub fn reset_transform_plan_compiles() {
        TRANSFORM_PLAN_COMPILES.with(|counter| counter.set(0));
    }

    pub fn transform_plan_compiles() -> usize {
        TRANSFORM_PLAN_COMPILES.with(|counter| counter.get())
    }

    pub(super) fn on_transform_plan_compile() {
        TRANSFORM_PLAN_COMPILES.with(|counter| counter.set(counter.get() + 1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::encoding::decode_bytes;
    use std::io::Write;

    fn source_of(content: &str, encoding: Option<&str>) -> SourceFile {
        let mut f = tempfile::NamedTempFile::new().unwrap();
        f.write_all(content.as_bytes()).unwrap();
        f.flush().unwrap();
        SourceFile::open(f.path(), f.path(), false, encoding, 1).unwrap()
    }

    fn layer(kind: &str, config: Value) -> LayerSpec {
        LayerSpec {
            id: "l".into(),
            kind: kind.into(),
            name: "l".into(),
            enabled: true,
            config: config.as_object().cloned().unwrap_or_default(),
        }
    }

    #[test]
    fn filter_level_and_range_layers() {
        let src = source_of("2024-01-01 INFO boot\n2024-01-02 ERROR fail\n2024-01-03 WARN slow\n", None);
        let layers = vec![layer("LEVEL", serde_json::json!({"levels":["ERROR","WARN"]}))];
        let visible = compute_base_visible(&src, &layers).unwrap().unwrap();
        assert_eq!(visible, vec![1, 2]);

        let range = vec![layer("RANGE", serde_json::json!({"start":2,"end":2}))];
        assert_eq!(compute_base_visible(&src, &range).unwrap().unwrap(), vec![1]);

        let filter = vec![layer("FILTER", serde_json::json!({"query":"fail","regex":false}))];
        assert_eq!(compute_base_visible(&src, &filter).unwrap().unwrap(), vec![1]);
    }

    #[test]
    fn time_and_json_layers() {
        let jsonl = r#"{"a":1,"msg":"x"}
{"a":2,"msg":"y"}
{"a":3,"msg":"z"}
"#;
        let src = source_of(jsonl, None);
        let layers = vec![layer("JSON_FIELD", serde_json::json!({"field":"a","operator":"gt","value":"1"}))];
        let visible = compute_base_visible(&src, &layers).unwrap().unwrap();
        assert_eq!(visible, vec![1, 2]);

        let time_src = source_of("2024-01-15 10:00:00 INFO a\n2024-01-15 11:00:00 INFO b\n", None);
        let layers = vec![layer(
            "TIME_RANGE_FILTER",
            serde_json::json!({"start_time":"2024-01-15 10:30:00","end_time":"","time_format":"auto"}),
        )];
        assert_eq!(compute_base_visible(&time_src, &layers).unwrap().unwrap(), vec![1]);
    }

    #[test]
    fn json_field_config_normalizes_field_and_numeric_values() {
        let src = source_of(
            "{\"v\":1,\"level\":\"INFO\"}\n{\"v\":2,\"level\":\"WARN\"}\n",
            None,
        );
        let padded = vec![layer(
            "JSON_FIELD",
            serde_json::json!({"field":" level ","operator":"equals","value":"INFO"}),
        )];
        assert_eq!(
            compute_base_visible(&src, &padded).unwrap().unwrap(),
            vec![0],
            "字段路径首尾空白应按 trim 后路径解析"
        );

        let numeric = vec![layer(
            "JSON_FIELD",
            serde_json::json!({"field":"v","operator":"equals","value":" 1 "}),
        )];
        assert_eq!(
            compute_base_visible(&src, &numeric).unwrap().unwrap(),
            vec![0],
            "数值 equals 输入首尾空白应与高亮数值语义一致"
        );

        let default_operator = vec![layer(
            "JSON_FIELD",
            serde_json::json!({"field":"level","value":"INFO"}),
        )];
        assert_eq!(
            compute_base_visible(&src, &default_operator).unwrap().unwrap(),
            vec![0],
            "缺省/空 operator 应按 equals 处理，与高亮/旧实现一致"
        );

        let blank = vec![layer(
            "JSON_FIELD",
            serde_json::json!({"field":"   ","operator":"equals","value":"x"}),
        )];
        assert_eq!(
            compute_base_visible(&src, &blank).unwrap().unwrap(),
            vec![0, 1],
            "纯空白字段应视为未激活"
        );

        let render_layers = crate::render::parse_render_layers(&serde_json::json!([{
            "id": "jf",
            "type": "JSON_FIELD_HIGHLIGHT",
            "name": "jf",
            "enabled": true,
            "config": {"field":"v","operator":"equals","value":" 1 "}
        }]))
        .unwrap();
        let rendered = crate::render::render_line_content(
            0,
            "{\"v\":1,\"level\":\"INFO\"}",
            &render_layers,
            false,
        );
        assert!(
            rendered.row_style.is_some(),
            "高亮数值 equals 已 trim 空白，过滤必须保持一致"
        );
    }

    #[test]
    fn json_field_numeric_thresholds_reject_non_finite_values() {
        use crate::plan::compute_plan;
        fn visible(plan: &crate::plan::PlanResult) -> Vec<u64> {
            match &plan.visible {
                Some(bitmap) => bitmap.to_vec(),
                None => (0..plan.universe).collect(),
            }
        }
        let src = source_of(
            "{\"v\":1}\n{\"v\":2}\nplain\n{\"v\":\"x\"}\n",
            None,
        );
        for (operator, value) in [
            ("gt", "1e999"),
            ("lt", "1e999"),
            ("gt", "inf"),
            ("lt", "-inf"),
            ("gt", "NaN"),
        ] {
            let layers = vec![layer(
                "JSON_FIELD",
                serde_json::json!({"field":"v","operator":operator,"value":value}),
            )];
            assert_eq!(
                visible(&compute_plan(&src, &layers, None, None).unwrap()),
                vec![0, 1, 2, 3],
                "非有限数值阈值 {operator} {value} 必须按无效配置整体 no-op，不得隐藏或误匹配任意行"
            );
        }

        let render_layers = crate::render::parse_render_layers(&serde_json::json!([{
            "id": "jf",
            "type": "JSON_FIELD_HIGHLIGHT",
            "name": "jf",
            "enabled": true,
            "config": {"field":"v","operator":"lt","value":"1e999"}
        }]))
        .unwrap();
        for line in ["{\"v\":1}", "{\"v\":2}"] {
            let rendered = crate::render::render_line_content(0, line, &render_layers, false);
            assert!(
                rendered.row_style.is_none(),
                "高亮路径不得把非有限阈值当作有效比较值: {line}"
            );
        }
    }

    #[test]
    fn missing_layer_config_keys_use_schema_defaults() {
        let time_src = source_of(
            "2024-12-31 23:59:59 INFO old\n2025-01-01 00:00:00 ERROR boundary\n2026-06-01 12:00:00 plain late\n",
            None,
        );
        let time_layer = vec![layer(
            "TIME_RANGE",
            serde_json::json!({"start": "2025-01-01 00:00:00"}),
        )];
        assert_eq!(
            compute_base_visible(&time_src, &time_layer).unwrap().unwrap(),
            vec![1, 2],
            "TIME_RANGE 缺少 pattern/format 时应使用 schema 默认值"
        );

        let level_src = source_of("INFO boot\nplain line\nERROR fail\n", None);
        let default_levels = vec![layer("LEVEL", serde_json::json!({}))];
        assert_eq!(
            compute_base_visible(&level_src, &default_levels).unwrap().unwrap(),
            vec![0, 2],
            "LEVEL 缺少 levels 时应默认全部等级"
        );
        let empty_levels = vec![layer("LEVEL", serde_json::json!({"levels": []}))];
        assert_eq!(
            compute_base_visible(&level_src, &empty_levels).unwrap().unwrap(),
            Vec::<u64>::new(),
            "显式空 levels 数组必须隐藏全部行"
        );
    }

    #[test]
    fn time_range_custom_format_is_strict_and_invalid_bound_keeps_all_rows() {
        // 旧 Python TimeRangeMatcher：
        // 1) format 严格按 strptime 匹配（不自动接受 T 分隔/小数秒/时区候选或通用回退）；
        // 2) 任一边界解析失败 => 整个图层不做时间过滤。
        let content = "2024-01-15 11:00:00 valid\n2024-01-15T11:00:00 iso-separator\n2024-01-15 11:00:00.500 fraction\n";
        let src = source_of(content, None);
        let strict = vec![layer(
            "TIME_RANGE",
            serde_json::json!({
                "pattern": r"^(\d{4}-\d{2}-\d{2}[T ]\d{2}:\d{2}:\d{2}(?:\.\d+)?)",
                "format": "%Y-%m-%d %H:%M:%S",
                "start": "2024-01-15 10:00:00",
                "end": ""
            }),
        )];
        assert_eq!(
            compute_base_visible(&src, &strict).unwrap().unwrap(),
            vec![0],
            "TIME_RANGE 自定义格式必须严格匹配，分隔符/小数秒不符的行应排除"
        );

        let bound_content = "2024-01-15 09:00:00 early\n2024-01-15 11:00:00 late\n";
        let src = source_of(bound_content, None);
        let invalid_end = vec![layer(
            "TIME_RANGE",
            serde_json::json!({
                "start": "2024-01-15 10:00:00",
                "end": "not-a-timestamp"
            }),
        )];
        assert_eq!(
            compute_base_visible(&src, &invalid_end).unwrap(),
            None,
            "任一边界解析失败时 TIME_RANGE 应整体 no-op（无有效条件层保留所有行），不得只按有效边界裁剪"
        );
    }

    #[test]
    fn time_range_percent_f_uses_python_microsecond_semantics() {
        let content = concat!(
            "2024-01-15 11:00:00.5 half\n",
            "2024-01-15 11:00:00.123456 full\n",
            "2024-01-15 11:00:00.1234567 too-many\n",
            "2024-01-15 11:00:00 missing\n",
        );
        let src = source_of(content, None);
        let layers = vec![layer(
            "TIME_RANGE",
            serde_json::json!({
                "pattern": r"^(\d{4}-\d{2}-\d{2} \d{2}:\d{2}:\d{2}(?:\.\d+)?)",
                "format": "%Y-%m-%d %H:%M:%S.%f",
                "start": "2024-01-15 11:00:00.1",
                "end": ""
            }),
        )];
        assert_eq!(
            compute_base_visible(&src, &layers).unwrap().unwrap(),
            vec![0, 1],
            "%f 应接受 1..6 位并右补零到微秒，拒绝缺失小数与 7 位小数"
        );
    }

    #[test]
    fn transform_whole_word_uses_unicode_word_boundaries_for_punctuation_and_cjk() {
        let run = |find: &str, content: &str| {
            transform_content(
                content,
                &[layer(
                    "TRANSFORM",
                    serde_json::json!({"find": find, "replace": "X", "wholeWord": true}),
                )],
            )
        };
        assert_eq!(run(".log", "a .log file"), "a X file");
        assert_eq!(run(".log", "foo.log"), "foo.log");
        assert_eq!(run("ERROR!", "say ERROR! now"), "say X now");
        assert_eq!(run("ERROR!", "ERROR!MORE"), "ERROR!MORE");
        assert_eq!(run("ERROR", "发生ERROR报错"), "发生ERROR报错");
        assert_eq!(run("ERROR", "，ERROR！"), "，X！");
        // 整词模式下正则捕获组引用仍按替换模板展开
        assert_eq!(
            transform_content(
                "id=42 ok",
                &[layer(
                    "TRANSFORM",
                    serde_json::json!({"find": r"id=(\d+)", "replace": "uid=$1", "regex": true, "wholeWord": true}),
                )],
            ),
            "uid=42 ok"
        );
        assert_eq!(
            transform_content(
                "foobar",
                &[layer(
                    "TRANSFORM",
                    serde_json::json!({"find": "foo|foobar", "replace": "X", "regex": true, "wholeWord": true}),
                )],
            ),
            "X",
            "整词正则应命中更长替代分支并可替换捕获组"
        );
    }

    #[test]
    fn disabled_ancestor_folder_and_system_managed_layers_do_not_filter() {
        let src = source_of("ERROR one\nINFO two\nERROR three\n", None);
        let dirty = serde_json::json!([
            {"id": "outer", "type": "FOLDER", "name": "outer", "enabled": false, "config": {}},
            {"id": "inner", "type": "FOLDER", "name": "inner", "enabled": true, "groupId": "outer", "config": {}},
            {
                "id": "grandchild", "type": "FILTER", "name": "gc", "enabled": true,
                "groupId": "inner", "config": {"query": "ERROR"}
            }
        ]);
        let parsed = parse_layers(&dirty).unwrap();
        assert_eq!(
            compute_base_visible(&src, &parsed).unwrap(),
            None,
            "祖先文件夹禁用时孙层不得参与过滤"
        );

        let enabled = serde_json::json!([
            {"id": "outer", "type": "FOLDER", "name": "outer", "enabled": true, "config": {}},
            {"id": "inner", "type": "FOLDER", "name": "inner", "enabled": true, "groupId": "outer", "config": {}},
            {
                "id": "grandchild", "type": "FILTER", "name": "gc", "enabled": true,
                "groupId": "inner", "config": {"query": "ERROR"}
            }
        ]);
        let parsed = parse_layers(&enabled).unwrap();
        assert_eq!(compute_base_visible(&src, &parsed).unwrap(), Some(vec![0, 2]));

        // 祖孙成环按无效处理；系统托管层不参与处理管线
        let broken = serde_json::json!([
            {"id": "a", "type": "FOLDER", "name": "a", "enabled": true, "groupId": "b", "config": {}},
            {"id": "b", "type": "FOLDER", "name": "b", "enabled": true, "groupId": "a", "config": {}},
            {"id": "c", "type": "FILTER", "name": "c", "enabled": true, "groupId": "a", "config": {"query": "ERROR"}},
            {"id": "sys", "type": "FILTER", "name": "sys", "enabled": true, "isSystemManaged": true, "config": {"query": "ERROR"}}
        ]);
        let parsed = parse_layers(&broken).unwrap();
        assert_eq!(compute_base_visible(&src, &parsed).unwrap(), None);
    }

    #[test]
    fn transforms_replace() {
        let layers = vec![layer(
            "TRANSFORM",
            serde_json::json!({"find":"secret","replace":"***"}),
        )];
        assert_eq!(transform_content("my secret value", &layers), "my *** value");
        assert_eq!(transform_content("ip 192.168.1.42", &[layer("demo.basics:anonymize", serde_json::json!({}))]), "ip [MASKED]");
    }

    #[test]
    fn transform_content_respects_switches_and_capture_references() {
        let run = |config: serde_json::Value, content: &str| {
            transform_content(content, &[layer("TRANSFORM", config)])
        };
        assert_eq!(
            run(serde_json::json!({"find":"a.b","replace":"X"}), "axb a.b"),
            "axb X"
        );
        assert_eq!(
            run(serde_json::json!({"find":"[x]","replace":"Y"}), "a [x] b"),
            "a Y b"
        );
        assert_eq!(
            run(serde_json::json!({"find":"foo","replace":"X"}), "FOO foo"),
            "X X"
        );
        assert_eq!(
            run(
                serde_json::json!({"find":"foo","replace":"X","caseSensitive":true}),
                "FOO foo"
            ),
            "FOO X"
        );
        assert_eq!(
            run(
                serde_json::json!({"find":"cat","replace":"X","wholeWord":true}),
                "cat scatter"
            ),
            "X scatter"
        );
        assert_eq!(
            run(serde_json::json!({"find":"cat","replace":"X"}), "cat scatter"),
            "X sXter"
        );
        assert_eq!(
            run(
                serde_json::json!({"find":"id=(\\d+)","replace":"uid=$1","regex":true}),
                "id=42 ok"
            ),
            "uid=42 ok"
        );
        assert_eq!(
            run(
                serde_json::json!({"find":"(\\w+)=(\\d+)","replace":"${2}:$0","regex":true}),
                "key=7"
            ),
            "7:key=7"
        );
        assert_eq!(
            run(
                serde_json::json!({"find":"id=(\\d+)","replace":"$$$1","regex":true}),
                "id=42"
            ),
            "$42"
        );
        assert_eq!(
            run(
                serde_json::json!({"find":"(\\d+)","replace":"<\\g<1>>","regex":true}),
                "v12"
            ),
            "v<12>"
        );
        // 非法正则 / 引用不存在的捕获组：原样返回不替换
        assert_eq!(
            run(serde_json::json!({"find":"[","replace":"X","regex":true}), "unchanged ["),
            "unchanged ["
        );
        assert_eq!(
            run(
                serde_json::json!({"find":"(a)","replace":"$9","regex":true}),
                "a"
            ),
            "a"
        );
    }

    #[test]
    fn encoding_decodes_lines() {
        let bytes = b"a\nb\n";
        assert_eq!(decode_bytes(bytes, "utf-8"), "a\nb\n");
    }

    #[test]
    fn transforms_before_filters_use_transformed_content_in_order() {
        use crate::plan::compute_plan;
        fn visible(plan: &crate::plan::PlanResult) -> Vec<u64> {
            match &plan.visible {
                Some(bitmap) => bitmap.to_vec(),
                None => (0..plan.universe).collect(),
            }
        }
        let transform = |find: &str, replace: &str| {
            layer(
                "TRANSFORM",
                serde_json::json!({
                    "find": find,
                    "replace": replace,
                    "regex": false,
                    "caseSensitive": true,
                    "wholeWord": false
                }),
            )
        };
        let filter = |query: &str| {
            layer(
                "FILTER",
                serde_json::json!({
                    "query": query,
                    "regex": false,
                    "caseSensitive": false,
                    "wholeWord": false
                }),
            )
        };

        let src = source_of("SECRET alpha\nother\nMASKED already\n", None);
        let plan = compute_plan(
            &src,
            &[transform("SECRET", "MASKED"), filter("MASKED")],
            None,
            None,
        )
        .unwrap();
        assert_eq!(visible(&plan), vec![0, 2], "TRANSFORM 之后的 FILTER 应检查转换后文本");

        let src_order = source_of("SECRET alpha\nMASKED already\nother\n", None);
        let plan_order = compute_plan(
            &src_order,
            &[filter("MASKED"), transform("SECRET", "MASKED")],
            None,
            None,
        )
        .unwrap();
        assert_eq!(visible(&plan_order), vec![1], "TRANSFORM 之前的 FILTER 检查原始文本");

        let src_inter = source_of("A one\nB two\nC three\n", None);
        let plan_inter = compute_plan(
            &src_inter,
            &[
                transform("A", "B"),
                filter("B"),
                transform("B", "C"),
                filter("C"),
            ],
            None,
            None,
        )
        .unwrap();
        assert_eq!(visible(&plan_inter), vec![0, 1], "多段交错 transform/filter 按顺序生效");

        let src_level = source_of("FAIL x\nINFO y\n", None);
        let level = layer("LEVEL", serde_json::json!({"levels":["ERROR"]}));
        let plan_level =
            compute_plan(&src_level, &[transform("FAIL", "ERROR"), level], None, None).unwrap();
        assert_eq!(visible(&plan_level), vec![0], "TRANSFORM 之后的 LEVEL 检查转换后文本");
    }

    #[test]
    fn time_range_filter_honors_time_format_selection() {
        use crate::plan::compute_plan;
        fn visible(plan: &crate::plan::PlanResult) -> Vec<u64> {
            match &plan.visible {
                Some(bitmap) => bitmap.to_vec(),
                None => (0..plan.universe).collect(),
            }
        }
        let src = source_of(
            "2024-06-01T12:00:00 INFO iso\n2024-06-01 12:00:00 INFO standard\n1705312245 INFO unix\n",
            None,
        );
        let iso = vec![layer(
            "TIME_RANGE_FILTER",
            serde_json::json!({
                "start_time": "2024-01-01T00:00:00Z",
                "end_time": "2024-12-31T23:59:59Z",
                "time_format": "iso"
            }),
        )];
        assert_eq!(visible(&compute_plan(&src, &iso, None, None).unwrap()), vec![0]);

        let standard = vec![layer(
            "TIME_RANGE_FILTER",
            serde_json::json!({
                "start_time": "2024-01-01 00:00:00",
                "end_time": "2024-12-31 23:59:59",
                "time_format": "standard"
            }),
        )];
        assert_eq!(visible(&compute_plan(&src, &standard, None, None).unwrap()), vec![1]);

        let unix = vec![layer(
            "TIME_RANGE_FILTER",
            serde_json::json!({
                "start_time": "1705312200",
                "end_time": "1705312300",
                "time_format": "unix"
            }),
        )];
        assert_eq!(visible(&compute_plan(&src, &unix, None, None).unwrap()), vec![2]);
    }

    #[test]
    fn time_range_filter_invalid_offset_bound_is_not_silently_shifted() {
        use crate::plan::compute_plan;
        fn visible(plan: &crate::plan::PlanResult) -> Vec<u64> {
            match &plan.visible {
                Some(bitmap) => bitmap.to_vec(),
                None => (0..plan.universe).collect(),
            }
        }
        let src = source_of(
            "2024-01-15T10:00:00Z INFO a\n2024-01-15T12:00:00Z INFO b\n",
            None,
        );
        for start_time in [
            "2024-01-15T12:00:00-24:00",
            "2024-01-15T12:00:00+99:99",
            "2024-01-15T12:00:00+0860",
        ] {
            let layers = vec![layer(
                "TIME_RANGE_FILTER",
                serde_json::json!({
                    "start_time": start_time,
                    "end_time": "",
                    "time_format": "auto"
                }),
            )];
            assert_eq!(
                visible(&compute_plan(&src, &layers, None, None).unwrap()),
                vec![0, 1],
                "非法时区偏移边界不得被解析为偏移后时间并裁掉行: {start_time}"
            );
        }
        let valid = vec![layer(
            "TIME_RANGE_FILTER",
            serde_json::json!({
                "start_time": "2024-01-15T18:30:00+08:00",
                "end_time": "",
                "time_format": "auto"
            }),
        )];
        assert_eq!(
            visible(&compute_plan(&src, &valid, None, None).unwrap()),
            vec![1],
            "合法 +08:00 边界应按 UTC 归一参与过滤（18:30+08:00 = 10:30Z，排除 10:00Z 行）"
        );
    }

    #[test]
    fn relative_time_invalid_config_noop_and_exclude_older_false_keeps_all() {
        use crate::plan::compute_plan;
        fn visible(plan: &crate::plan::PlanResult) -> Vec<u64> {
            match &plan.visible {
                Some(bitmap) => bitmap.to_vec(),
                None => (0..plan.universe).collect(),
            }
        }
        let src = source_of(
            "2020-01-01T00:00:00Z INFO old\n2024-01-01T00:00:00Z INFO new\nno timestamp here\n",
            None,
        );
        let all = vec![0, 1, 2];
        for config in [
            serde_json::json!({"unit":"weeks","value":"2"}),
            serde_json::json!({"unit":"HOURS","value":"2"}),
            serde_json::json!({"unit":"","value":"2"}),
            serde_json::json!({"unit":"hours","value":"0"}),
            serde_json::json!({"unit":"hours","value":"-1"}),
            serde_json::json!({"unit":"hours","value":"abc"}),
            serde_json::json!({"unit":"hours","value":"nan"}),
            serde_json::json!({"unit":"hours","value":"inf"}),
            serde_json::json!({"unit":"hours","value":"2","anchor":"weeks"}),
            serde_json::json!({"unit":"days","value":"100000000","anchor":"now"}),
            serde_json::json!({"unit":"days","value":"100000000","anchor":"latest"}),
        ] {
            let layers = vec![layer("RELATIVE_TIME_FILTER", config.clone())];
            let plan = compute_plan(&src, &layers, None, None).unwrap();
            assert_eq!(visible(&plan), all, "非法配置必须 no-op: {config}");
        }

        let layers_false = vec![layer(
            "RELATIVE_TIME_FILTER",
            serde_json::json!({"unit":"hours","value":"1","anchor":"now","exclude_older":false}),
        )];
        let plan_false = compute_plan(&src, &layers_false, None, None).unwrap();
        assert_eq!(visible(&plan_false), all, "exclude_older=false 必须保留全部行");

        let latest_src = source_of(
            "2024-06-01T10:00:00Z INFO latest\n2024-06-01T08:30:00Z INFO old\n",
            None,
        );
        let layers_default = vec![layer(
            "RELATIVE_TIME_FILTER",
            serde_json::json!({"anchor":"latest"}),
        )];
        let plan_default = compute_plan(&latest_src, &layers_default, None, None).unwrap();
        assert_eq!(visible(&plan_default), vec![0], "缺省 value/unit 应默认最近 1 小时");
    }

    #[test]
    fn crlf_filter_and_ordered_transform_match_without_trailing_cr() {
        let src = source_of("ERROR alpha\r\nINFO beta\r\nERROR gamma\r\n", None);
        let filter = vec![layer(
            "FILTER",
            serde_json::json!({"query":"ERROR alpha$","regex":true}),
        )];
        assert_eq!(
            compute_base_visible(&src, &filter).unwrap().unwrap(),
            vec![0],
            "普通 FILTER 正则锚定不得被行尾 \\r 阻断"
        );

        let ordered = vec![
            layer(
                "TRANSFORM",
                serde_json::json!({"find":"alpha","replace":"omega","regex":false,"caseSensitive":true}),
            ),
            layer(
                "FILTER",
                serde_json::json!({"query":"omega$","regex":true}),
            ),
        ];
        assert_eq!(
            compute_base_visible(&src, &ordered).unwrap().unwrap(),
            vec![0],
            "TRANSFORM 后置过滤使用同一行内容语义"
        );
    }

    #[test]
    fn line_leading_bom_is_content_for_filter_and_transform() {
        let src = source_of("first\n\u{feff}ERROR alpha\nINFO beta\n", None);
        let filter = vec![layer(
            "FILTER",
            serde_json::json!({"query":"^\u{feff}ERROR","regex":true}),
        )];
        assert_eq!(
            compute_base_visible(&src, &filter).unwrap().unwrap(),
            vec![1],
            "行首 U+FEFF 是行内容，不应被后续 NFA/过滤解码剥离"
        );

        let ordered = vec![
            layer(
                "TRANSFORM",
                serde_json::json!({"find":"^\u{feff}ERROR","replace":"WARN","regex":true}),
            ),
            layer(
                "FILTER",
                serde_json::json!({"query":"WARN alpha","regex":false}),
            ),
        ];
        assert_eq!(
            compute_base_visible(&src, &ordered).unwrap().unwrap(),
            vec![1],
            "有序 TRANSFORM 与后续 FILTER 使用同一行内容语义"
        );
    }

    #[test]
    fn level_stats_use_highest_priority_per_line() {
        let source = source_of(
            "WARN slow then ERROR boom\nERROR ERROR repeated\nfatal lower case\nINFO ok\nDEBUG trace TRACE\nplain line\n",
            None,
        );
        let counts = count_log_levels(&source);
        assert_eq!(counts["ERROR"], 2);
        assert_eq!(counts["WARN"], 0);
        assert_eq!(counts["FATAL"], 1);
        assert_eq!(counts["INFO"], 1);
        assert_eq!(counts["DEBUG"], 1);
        assert_eq!(counts["TRACE"], 0);
        assert_eq!(counts.values().sum::<u64>(), 5);
    }

    #[test]
    fn parse_search_config_defaults_include_hidden_off_and_accepts_true() {
        let default = parse_search_config(Some(&serde_json::json!({"query": "ERROR"})))
            .unwrap()
            .unwrap();
        assert!(!default.include_hidden);
        let enabled = parse_search_config(Some(&serde_json::json!({
            "query": "ERROR",
            "includeHidden": true
        })))
        .unwrap()
        .unwrap();
        assert!(enabled.include_hidden);
        assert!(parse_search_config(Some(&serde_json::json!({
            "query": "ERROR",
            "includeHidden": "yes"
        })))
        .is_err());
    }

    #[test]
    fn transform_plan_matches_legacy_per_call_compilation() {
        let legacy_transform = |content: &str, layers: &[LayerSpec]| -> String {
            let mut current = content.to_string();
            for layer in layers {
                if let Some(transform) = CompiledTransform::compile(layer) {
                    current = transform.apply(&current);
                }
            }
            current
        };
        let sets: Vec<(&str, serde_json::Value)> = vec![
            ("literal", serde_json::json!([{"id":"t","type":"TRANSFORM","enabled":true,"config":{"find":"user_id=","replace":"uid="}}])),
            ("replace-kind", serde_json::json!([{"id":"t","type":"REPLACE","enabled":true,"config":{"find":"Database","replace":"DB"}}])),
            ("regex-captures", serde_json::json!([{"id":"t","type":"TRANSFORM","enabled":true,"config":{"find":"user_id=(\\d+)","replace":"uid=$1","regex":true}}])),
            ("named-captures", serde_json::json!([{"id":"t","type":"TRANSFORM","enabled":true,"config":{"find":"(?P<num>\\d+)","replace":"[${num}]","regex":true}}])),
            ("brace-captures", serde_json::json!([{"id":"t","type":"TRANSFORM","enabled":true,"config":{"find":"(\\d+)","replace":"${1}!","regex":true}}])),
            ("dollar-escape", serde_json::json!([{"id":"t","type":"TRANSFORM","enabled":true,"config":{"find":"x","replace":"$$1","regex":false}}])),
            ("invalid-group-ref", serde_json::json!([{"id":"t","type":"TRANSFORM","enabled":true,"config":{"find":"(\\d+)","replace":"$2","regex":true}}])),
            ("case-sensitive", serde_json::json!([{"id":"t","type":"TRANSFORM","enabled":true,"config":{"find":"foo","replace":"X","caseSensitive":true}}])),
            ("case-insensitive", serde_json::json!([{"id":"t","type":"TRANSFORM","enabled":true,"config":{"find":"foo","replace":"X"}}])),
            ("whole-word", serde_json::json!([{"id":"t","type":"TRANSFORM","enabled":true,"config":{"find":"ERROR","replace":"LVL","wholeWord":true}}])),
            ("regex-whole-word", serde_json::json!([{"id":"t","type":"TRANSFORM","enabled":true,"config":{"find":"foo|foobar","replace":"X","regex":true,"wholeWord":true}}])),
            ("captures-regex-whole", serde_json::json!([{"id":"t","type":"TRANSFORM","enabled":true,"config":{"find":"id=(\\d+)","replace":"uid=$1","regex":true,"wholeWord":true}}])),
            ("empty-find", serde_json::json!([{"id":"t","type":"TRANSFORM","enabled":true,"config":{"find":"","replace":"X"}}])),
            ("missing-replace", serde_json::json!([{"id":"t","type":"TRANSFORM","enabled":true,"config":{"find":"foo"}}])),
            ("invalid-regex", serde_json::json!([{"id":"t","type":"TRANSFORM","enabled":true,"config":{"find":"(","replace":"X","regex":true}}])),
            ("disabled", serde_json::json!([{"id":"t","type":"TRANSFORM","enabled":false,"config":{"find":"foo","replace":"X"}}])),
            ("anonymize", serde_json::json!([{"id":"t","type":"demo.basics:anonymize","enabled":true,"config":{}}])),
            ("unknown-kind", serde_json::json!([{"id":"t","type":"FILTER","enabled":true,"config":{"query":"foo"}}])),
            ("multi-chain", serde_json::json!([
                {"id":"t1","type":"TRANSFORM","enabled":true,"config":{"find":"user_id=(\\d+)","replace":"uid=$1","regex":true}},
                {"id":"r1","type":"REPLACE","enabled":true,"config":{"find":"Database","replace":"DB"}},
                {"id":"t2","type":"TRANSFORM","enabled":true,"config":{"find":"ERROR","replace":"ERR","wholeWord":true}}
            ])),
            ("invalid-then-valid", serde_json::json!([
                {"id":"t1","type":"TRANSFORM","enabled":true,"config":{"find":"(","replace":"X","regex":true}},
                {"id":"t2","type":"TRANSFORM","enabled":true,"config":{"find":"foo","replace":"bar"}}
            ])),
        ];
        let inputs = vec![
            "Database connection failed for user_id=42 ERROR foo.log 发生ERROR报错 ，ERROR！",
            "foo FOO .log a .log x $$1 192.168.1.42",
            "id=7 foobar foo ERROR!MORE ERROR! ok",
            "",
        ];
        for (name, value) in &sets {
            let layers = parse_layers(value).unwrap();
            let plan = TransformPlan::compile(&layers);
            for input in &inputs {
                let expected = legacy_transform(input, &layers);
                let actual = plan.apply(input);
                assert_eq!(actual, expected, "set={name} input={input:?}");
                assert_eq!(transform_content(input, &layers), expected, "transform_content set={name} input={input:?}");
            }
        }
        let empty = TransformPlan::compile(&[]);
        assert!(empty.is_empty());
        assert_eq!(empty.apply("unchanged"), "unchanged");
    }
}

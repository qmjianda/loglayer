//! 显示规则求值与可见行渲染段（主题无关 `style_token`）。
//!
//! 仅对请求的可见行内容求值；`style_token` 编码最终视觉语义（颜色/透明度/搜索标记），
//! 前端只负责把 token 映射为主题 CSS，不重新执行规则或解析不可见行。

use crate::json_data::resolve_field_ref;
use crate::layers::{parse_finite_f64, LayerSpec, TransformPlan};
use crate::plan::PlanResult;
use crate::search::word_boundary_ok;
use crate::source::{CoreError, SourceFile};
use regex::{Regex, RegexBuilder};
use serde_json::{Map, Value};

/// 单个渲染段的样式 token（与主题无关）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StyleSegment {
    /// 字节范围 `[start, end)`（基于 UTF-8 内容）。
    pub start: usize,
    pub end: usize,
    pub style_token: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RowStyleTokens {
    pub background_token: Option<String>,
    pub color_token: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderedRow {
    /// 物理行号（0-based）。
    pub line: u64,
    pub segments: Vec<StyleSegment>,
    pub row_style: Option<RowStyleTokens>,
}

/// 渲染图层（解析自图层 Value，保留 groupId/系统托管标记以计算文件夹级联启用）。
#[derive(Debug, Clone)]
pub struct RenderLayer {
    pub id: String,
    pub kind: String,
    pub enabled: bool,
    pub group_id: Option<String>,
    pub is_system_managed: bool,
    pub config: Map<String, Value>,
}

pub fn parse_render_layers(value: &Value) -> Result<Vec<RenderLayer>, CoreError> {
    let Some(array) = value.as_array() else {
        return Err(CoreError::InvalidData(
            "layers_json must be a JSON array".into(),
        ));
    };
    let mut raw = Vec::with_capacity(array.len());
    for entry in array {
        let Some(obj) = entry.as_object() else {
            return Err(CoreError::InvalidData(
                "layer entry must be an object".into(),
            ));
        };
        let kind = obj
            .get("type")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| CoreError::InvalidData("layer entry missing type".into()))?
            .to_string();
        raw.push(RenderLayer {
            id: obj.get("id").and_then(Value::as_str).unwrap_or("").to_string(),
            kind,
            enabled: obj.get("enabled").and_then(Value::as_bool).unwrap_or(true),
            group_id: obj
                .get("groupId")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(str::to_string),
            is_system_managed: obj
                .get("isSystemManaged")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            config: obj
                .get("config")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default(),
        });
    }
    let by_id: std::collections::HashMap<String, usize> = raw
        .iter()
        .enumerate()
        .map(|(i, layer)| (layer.id.clone(), i))
        .collect();
    fn effectively_enabled(
        index: usize,
        layers: &[RenderLayer],
        by_id: &std::collections::HashMap<String, usize>,
        depth: usize,
    ) -> bool {
        let layer = &layers[index];
        if !layer.enabled || layer.is_system_managed {
            return false;
        }
        let Some(parent_id) = layer.group_id.as_deref() else {
            return true;
        };
        if depth > 64 {
            return false;
        }
        match by_id.get(parent_id) {
            Some(&parent) => effectively_enabled(parent, layers, by_id, depth + 1),
            None => true,
        }
    }
    let mut out = Vec::with_capacity(raw.len());
    for index in 0..raw.len() {
        if effectively_enabled(index, &raw, &by_id, 0) {
            out.push(raw[index].clone());
        }
    }
    Ok(out)
}

pub fn highlight_style_token(color: &str, opacity: u32, is_search: bool) -> String {
    format!(
        "highlight|{}|{}|{}",
        color.trim(),
        opacity.min(100),
        if is_search { 1 } else { 0 }
    )
}

pub fn rowtint_style_token(color: &str, raw_opacity: Option<&Value>) -> String {
    format!(
        "rowtint|{}|{}",
        color.trim(),
        normalize_tint_opacity(raw_opacity)
    )
}

pub fn normalize_tint_opacity(raw: Option<&Value>) -> u32 {
    let Some(value) = raw else {
        return 20;
    };
    let value = match value {
        Value::Null => return 20,
        Value::Number(n) => n.as_f64(),
        Value::String(s) if s.trim().is_empty() => return 20,
        Value::String(s) => parse_finite_f64(s),
        _ => None,
    };
    match value {
        Some(number) if number.is_finite() => number.round().clamp(0.0, 100.0) as u32,
        _ => 20,
    }
}

fn config_str<'a>(config: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    config.get(key).and_then(Value::as_str)
}

fn config_bool(config: &Map<String, Value>, key: &str) -> bool {
    config.get(key).and_then(Value::as_bool).unwrap_or(false)
}

fn config_u32(config: &Map<String, Value>, key: &str, default: u32) -> u32 {
    match config.get(key) {
        Some(Value::Number(n)) => n
            .as_f64()
            .filter(|v| v.is_finite())
            .map(|v| v.round().clamp(0.0, 100.0) as u32)
            .unwrap_or(default),
        _ => default,
    }
}

#[derive(Debug)]
struct TextMatcher {
    re: Regex,
    whole_word: bool,
    whole_wrapper: Option<Regex>,
}

impl TextMatcher {
    fn compile(config: &Map<String, Value>) -> Option<Self> {
        let source = config_str(config, "query")
            .or_else(|| config_str(config, "pattern"))
            .unwrap_or("");
        if source.is_empty() {
            return None;
        }
        let regex_mode = config_bool(config, "regex");
        let case_sensitive = config_bool(config, "caseSensitive");
        let whole_word = config_bool(config, "wholeWord");
        let base = if regex_mode {
            source.to_string()
        } else {
            regex::escape(source)
        };
        let re = RegexBuilder::new(&base)
            .case_insensitive(!case_sensitive)
            .build()
            .ok()?;
        let whole_wrapper = if regex_mode && whole_word {
            crate::search::compile_whole_word_wrapper(&base, !case_sensitive)
        } else {
            None
        };
        Some(Self {
            re,
            whole_word,
            whole_wrapper,
        })
    }

    fn matches(&self, content: &str) -> bool {
        if let Some(wrapper) = &self.whole_wrapper {
            return wrapper.is_match(content);
        }
        let matched = self
            .re
            .find_iter(content)
            .any(|matched| !self.whole_word || word_boundary_ok(content, matched.start(), matched.end()));
        matched
    }

    fn highlight_segments(&self, content: &str, token: &str) -> Vec<StyleSegment> {
        let spans: Vec<(usize, usize)> = if let Some(wrapper) = &self.whole_wrapper {
            whole_wrapper_spans(content, wrapper)
        } else {
            self.re
                .find_iter(content)
                .filter(|matched| {
                    !self.whole_word
                        || word_boundary_ok(content, matched.start(), matched.end())
                })
                .map(|matched| (matched.start(), matched.end()))
                .collect()
        };
        let mut segments = Vec::new();
        for (start, end) in spans {
            if end > start {
                segments.push(StyleSegment {
                    start,
                    end,
                    style_token: token.to_string(),
                });
            }
        }
        segments
    }
}

fn whole_wrapper_spans(content: &str, wrapper: &Regex) -> Vec<(usize, usize)> {
    let mut spans = Vec::new();
    let mut search_from = 0usize;
    while search_from <= content.len() {
        let Some(caps) = wrapper.captures_at(content, search_from) else {
            break;
        };
        let Some(base) = caps.get(1) else {
            break;
        };
        if base.end() > base.start() {
            spans.push((base.start(), base.end()));
        }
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
    spans
}

fn level_default_color(level: &str) -> &'static str {
    match level {
        "ERROR" => "#ef4444",
        "WARN" => "#f59e0b",
        "INFO" => "#3b82f6",
        "DEBUG" => "#10b981",
        "TRACE" => "#8b5cf6",
        "FATAL" => "#dc2626",
        _ => "#3b82f6",
    }
}

#[derive(Debug)]
struct LevelMatcher {
    re: Regex,
    token: String,
}

#[derive(Debug)]
struct JsonStructuredOp {
    token_re: Regex,
    key_token: String,
    value_token: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum JsonFieldOperator {
    Equals,
    Contains,
    Regex,
    Exists,
    Gt,
    Lt,
}

#[derive(Debug)]
struct JsonFieldOp {
    field: String,
    operator: JsonFieldOperator,
    value: String,
    ignore_case: bool,
    regex: Option<Regex>,
    number: Option<f64>,
    token: String,
}

#[derive(Debug)]
enum RenderOp {
    Highlight {
        matcher: TextMatcher,
        token: String,
    },
    RowTint {
        matcher: TextMatcher,
        token: String,
    },
    Levels(Vec<LevelMatcher>),
    JsonStructured(JsonStructuredOp),
    JsonField(JsonFieldOp),
}

/// 视图级不可变预编译渲染计划：图层配置/正则只编译一次，逐行求值只做匹配与分段。
#[derive(Debug)]
pub struct RenderPlan {
    ops: Vec<RenderOp>,
}

fn compile_json_structured_op(config: &Map<String, Value>) -> Option<JsonStructuredOp> {
    const PATTERN: &str =
        r#""(?:\\.|[^"\\])*"|-?\d+(?:\.\d+)?(?:[eE][+-]?\d+)?|\btrue\b|\bfalse\b|\bnull\b"#;
    let token_re = Regex::new(PATTERN).ok()?;
    let key_color = config_str(config, "keyColor").unwrap_or("#3b82f6");
    let value_color = config_str(config, "valueColor").unwrap_or("#10b981");
    Some(JsonStructuredOp {
        token_re,
        key_token: highlight_style_token(key_color, 100, false),
        value_token: highlight_style_token(value_color, 100, false),
    })
}

fn compile_json_field_op(config: &Map<String, Value>) -> Option<JsonFieldOp> {
    let field = config_str(config, "field").map(str::trim).unwrap_or("");
    if field.is_empty() {
        return None;
    }
    let operator_raw = config_str(config, "operator")
        .filter(|s| !s.is_empty())
        .unwrap_or("equals");
    let operator = match operator_raw {
        "equals" => JsonFieldOperator::Equals,
        "contains" => JsonFieldOperator::Contains,
        "regex" => JsonFieldOperator::Regex,
        "exists" => JsonFieldOperator::Exists,
        "gt" => JsonFieldOperator::Gt,
        "lt" => JsonFieldOperator::Lt,
        _ => return None,
    };
    let value = match config.get("value") {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Null) | None => String::new(),
        Some(other) => other.to_string(),
    };
    if operator != JsonFieldOperator::Exists && value.is_empty() {
        return None;
    }
    let ignore_case = config_bool(config, "ignoreCase");
    let regex = if operator == JsonFieldOperator::Regex {
        Some(Regex::new(&value).ok()?)
    } else {
        None
    };
    let number = if operator == JsonFieldOperator::Gt || operator == JsonFieldOperator::Lt {
        Some(parse_finite_f64(&value)?)
    } else {
        None
    };
    let color = config_str(config, "color")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("#ef4444");
    let token = rowtint_style_token(color, config.get("opacity"));
    Some(JsonFieldOp {
        field: field.to_string(),
        operator,
        value,
        ignore_case,
        regex,
        number,
        token,
    })
}

impl RenderPlan {
    pub fn compile(layers: &[RenderLayer], json_lines: bool) -> Self {
        #[cfg(test)]
        test_hook::on_render_plan_compile();
        let mut ops = Vec::new();
        for layer in layers {
            if !layer.enabled || layer.is_system_managed {
                continue;
            }
            match layer.kind.as_str() {
                "HIGHLIGHT" => {
                    let Some(matcher) = TextMatcher::compile(&layer.config) else {
                        continue;
                    };
                    let color = config_str(&layer.config, "color").unwrap_or("#3b82f6");
                    let opacity = config_u32(&layer.config, "opacity", 100);
                    let is_search = config_bool(&layer.config, "isSearch");
                    ops.push(RenderOp::Highlight {
                        matcher,
                        token: highlight_style_token(color, opacity, is_search),
                    });
                }
                "ROWTINT" => {
                    let Some(matcher) = TextMatcher::compile(&layer.config) else {
                        continue;
                    };
                    let color = config_str(&layer.config, "color").unwrap_or("#3b82f6");
                    let token = rowtint_style_token(color, layer.config.get("opacity"));
                    ops.push(RenderOp::RowTint { matcher, token });
                }
                "LEVEL" => {
                    let configured: Vec<String> = layer
                        .config
                        .get("levels")
                        .and_then(Value::as_array)
                        .map(|items| {
                            items
                                .iter()
                                .filter_map(Value::as_str)
                                .filter(|s| !s.is_empty())
                                .map(str::to_string)
                                .collect()
                        })
                        .unwrap_or_else(|| {
                            ["ERROR", "WARN", "INFO", "DEBUG", "TRACE", "FATAL"]
                                .iter()
                                .map(|s| s.to_string())
                                .collect()
                        });
                    let fallback = config_str(&layer.config, "color").unwrap_or("#3b82f6");
                    let mut levels = Vec::new();
                    for level in configured {
                        let color = match level.as_str() {
                            "ERROR" | "WARN" | "INFO" | "DEBUG" | "TRACE" | "FATAL" => {
                                level_default_color(&level)
                            }
                            _ => fallback,
                        };
                        let pattern = regex::escape(&level);
                        let Ok(re) = RegexBuilder::new(&pattern).case_insensitive(true).build()
                        else {
                            continue;
                        };
                        levels.push(LevelMatcher {
                            re,
                            token: highlight_style_token(color, 100, false),
                        });
                    }
                    if !levels.is_empty() {
                        ops.push(RenderOp::Levels(levels));
                    }
                }
                "JSON_STRUCTURED" => {
                    if let Some(op) = compile_json_structured_op(&layer.config) {
                        ops.push(RenderOp::JsonStructured(op));
                    }
                }
                "JSON_FIELD_HIGHLIGHT" => {
                    if let Some(op) = compile_json_field_op(&layer.config) {
                        ops.push(RenderOp::JsonField(op));
                    }
                }
                _ => {}
            }
        }
        if json_lines {
            if let Some(op) = compile_json_structured_op(&Map::new()) {
                ops.push(RenderOp::JsonStructured(op));
            }
        }
        Self { ops }
    }

    pub fn is_empty(&self) -> bool {
        self.ops.is_empty()
    }

    pub fn render_line(&self, line: u64, content: &str) -> RenderedRow {
        let mut segments = Vec::new();
        let mut row_style: Option<RowStyleTokens> = None;
        for op in &self.ops {
            match op {
                RenderOp::Highlight { matcher, token } => {
                    segments.extend(matcher.highlight_segments(content, token));
                }
                RenderOp::RowTint { matcher, token } => {
                    if matcher.matches(content) {
                        merge_row_style(
                            &mut row_style,
                            Some(RowStyleTokens {
                                background_token: Some(token.clone()),
                                color_token: None,
                            }),
                        );
                    }
                }
                RenderOp::Levels(levels) => {
                    for level in levels {
                        for matched in level.re.find_iter(content) {
                            if !word_boundary_ok(content, matched.start(), matched.end()) {
                                continue;
                            }
                            segments.push(StyleSegment {
                                start: matched.start(),
                                end: matched.end(),
                                style_token: level.token.clone(),
                            });
                        }
                    }
                }
                RenderOp::JsonStructured(op) => {
                    let trimmed = content.trim();
                    if !trimmed.starts_with('{') {
                        continue;
                    }
                    match serde_json::from_str::<Value>(trimmed) {
                        Ok(Value::Object(_)) => {}
                        _ => continue,
                    }
                    for matched in op.token_re.find_iter(content) {
                        let token = matched.as_str();
                        let is_key = if token.starts_with('"') {
                            let mut cursor = matched.end();
                            let bytes = content.as_bytes();
                            while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
                                cursor += 1;
                            }
                            cursor < bytes.len() && bytes[cursor] == b':'
                        } else {
                            false
                        };
                        segments.push(StyleSegment {
                            start: matched.start(),
                            end: matched.end(),
                            style_token: if is_key {
                                op.key_token.clone()
                            } else {
                                op.value_token.clone()
                            },
                        });
                    }
                }
                RenderOp::JsonField(op) => {
                    let trimmed = content.trim();
                    if !trimmed.starts_with('{') {
                        continue;
                    }
                    let Ok(parsed) = serde_json::from_str::<Value>(trimmed) else {
                        continue;
                    };
                    if !parsed.is_object() {
                        continue;
                    }
                    let found = resolve_field_ref(&parsed, &op.field);
                    let matched = match op.operator {
                        JsonFieldOperator::Exists => found.is_some(),
                        _ => {
                            let Some(actual) = found else {
                                continue;
                            };
                            match op.operator {
                                JsonFieldOperator::Equals => {
                                    equals_json_value(actual, &op.value, op.ignore_case)
                                }
                                JsonFieldOperator::Contains => match actual {
                                    Value::String(s) => {
                                        if op.ignore_case {
                                            s.to_lowercase().contains(&op.value.to_lowercase())
                                        } else {
                                            s.contains(&op.value)
                                        }
                                    }
                                    _ => false,
                                },
                                JsonFieldOperator::Regex => match (actual, &op.regex) {
                                    (Value::String(s), Some(re)) => re.is_match(s),
                                    _ => false,
                                },
                                JsonFieldOperator::Gt | JsonFieldOperator::Lt => {
                                    match (actual, op.number) {
                                        (Value::Number(n), Some(threshold)) => n
                                            .as_f64()
                                            .map(|v| {
                                                if op.operator == JsonFieldOperator::Gt {
                                                    v > threshold
                                                } else {
                                                    v < threshold
                                                }
                                            })
                                            .unwrap_or(false),
                                        _ => false,
                                    }
                                }
                                JsonFieldOperator::Exists => unreachable!(),
                            }
                        }
                    };
                    if matched {
                        merge_row_style(
                            &mut row_style,
                            Some(RowStyleTokens {
                                background_token: Some(op.token.clone()),
                                color_token: None,
                            }),
                        );
                    }
                }
            }
        }
        RenderedRow {
            line,
            segments,
            row_style,
        }
    }
}

pub fn compile_render_plan(layers: &[RenderLayer], json_lines: bool) -> RenderPlan {
    RenderPlan::compile(layers, json_lines)
}

pub fn render_line_with_plan(line: u64, content: &str, plan: &RenderPlan) -> RenderedRow {
    plan.render_line(line, content)
}

fn equals_json_value(actual: &Value, target: &str, ignore_case: bool) -> bool {
    match actual {
        Value::String(s) => {
            if ignore_case {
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

fn merge_row_style(current: &mut Option<RowStyleTokens>, next: Option<RowStyleTokens>) {
    let Some(next) = next else { return };
    match current {
        Some(style) => {
            if next.background_token.is_some() {
                style.background_token = next.background_token;
            }
            if next.color_token.is_some() {
                style.color_token = next.color_token;
            }
        }
        None => *current = Some(next),
    }
}

/// 对单行内容按图层顺序求值，返回渲染段与行样式 token（单个图层失败隔离）。
pub fn render_line_content(
    line: u64,
    content: &str,
    layers: &[RenderLayer],
    json_lines: bool,
) -> RenderedRow {
    if !json_lines && layers.iter().all(|layer| !layer.enabled || layer.is_system_managed) {
        return RenderedRow {
            line,
            segments: Vec::new(),
            row_style: None,
        };
    }
    RenderPlan::compile(layers, json_lines).render_line(line, content)
}

pub const VIEW_LINE_MAX_BYTES: usize = 10_000;
pub const VIEW_LINE_TRUNCATED_MARKER: &str = "... [truncated]";

/// 统一的行内容清洗与字节上限截断契约：移除 CR、将行内 LF 替换为空格；
/// 超过 `max_bytes` 时按 UTF-8 字符边界截断，`mark_truncated` 为真则追加 `... [truncated]`。
/// 渲染、导出与工作区搜索结果内容共用此函数，避免超长行响应/显示漂移。
pub fn clean_and_truncate_line(raw: &str, max_bytes: usize, mark_truncated: bool) -> String {
    let cleaned = raw.replace('\r', "").replace('\n', " ");
    let (mut content, truncated) = if cleaned.len() > max_bytes {
        let mut end = max_bytes;
        while end > 0 && !cleaned.is_char_boundary(end) {
            end -= 1;
        }
        (cleaned[..end].to_string(), true)
    } else {
        (cleaned, false)
    };
    if mark_truncated && truncated {
        content.push_str(VIEW_LINE_TRUNCATED_MARKER);
    }
    content
}

/// 与宿主行读取契约一致：CR 清除/行内 LF 转空格，按 UTF-8 边界截断到 10000 字节并追加标记，再应用 Transform。
fn prepare_visible_line_text(raw: &str, transform_plan: &TransformPlan) -> String {
    let content = clean_and_truncate_line(raw, VIEW_LINE_MAX_BYTES, true);
    if transform_plan.is_empty() {
        content
    } else {
        transform_plan.apply(&content)
    }
}

/// 仅对请求的可见行窗口求值渲染段（不可见行不解码、不解析）。
pub fn render_visible_rows(
    source: &SourceFile,
    plan: &PlanResult,
    start_visual: u64,
    count: usize,
    transform_layers: &[LayerSpec],
    layers: &[RenderLayer],
    json_lines: bool,
) -> Result<Vec<RenderedRow>, CoreError> {
    if count == 0 {
        return Ok(Vec::new());
    }
    let visible_len = match &plan.visible {
        Some(bitmap) => bitmap.count(),
        None => source.line_count(),
    };
    if start_visual >= visible_len {
        return Ok(Vec::new());
    }
    let end = (start_visual + count as u64).min(visible_len);
    let transform_plan = TransformPlan::compile(transform_layers);
    let render_plan = RenderPlan::compile(layers, json_lines);
    let mut physicals = Vec::with_capacity((end - start_visual) as usize);
    for visual in start_visual..end {
        match &plan.visible {
            Some(bitmap) => {
                if let Some(line) = bitmap.select(visual) {
                    physicals.push(line);
                }
            }
            None => physicals.push(visual),
        }
    }
    let raws = source.read_physical_lines(&physicals);
    let mut rows = Vec::with_capacity(physicals.len());
    for (physical, raw) in physicals.into_iter().zip(raws) {
        let Some(raw) = raw else {
            continue;
        };
        let text = prepare_visible_line_text(&raw, &transform_plan);
        rows.push(render_line_with_plan(physical, &text, &render_plan));
    }
    Ok(rows)
}

#[cfg(test)]
pub(crate) mod test_hook {
    use std::cell::Cell;

    thread_local! {
        static RENDER_PLAN_COMPILES: Cell<usize> = const { Cell::new(0) };
    }

    pub fn reset_render_plan_compiles() {
        RENDER_PLAN_COMPILES.with(|counter| counter.set(0));
    }

    pub fn render_plan_compiles() -> usize {
        RENDER_PLAN_COMPILES.with(|counter| counter.get())
    }

    pub(super) fn on_render_plan_compile() {
        RENDER_PLAN_COMPILES.with(|counter| counter.set(counter.get() + 1));
    }
}

#[cfg(test)]
mod legacy_reference {
    use super::*;
    use crate::search::word_boundary_ok;
    use serde_json::{Map, Value};

    fn text_matcher(config: &Map<String, Value>) -> Option<(Regex, Option<Regex>)> {
        let source = config_str(config, "query")
            .or_else(|| config_str(config, "pattern"))
            .unwrap_or("");
        if source.is_empty() {
            return None;
        }
        let regex_mode = config_bool(config, "regex");
        let case_sensitive = config_bool(config, "caseSensitive");
        let whole_word = config_bool(config, "wholeWord");
        let base = if regex_mode {
            source.to_string()
        } else {
            regex::escape(source)
        };
        let re = RegexBuilder::new(&base)
            .case_insensitive(!case_sensitive)
            .build()
            .ok()?;
        let whole_wrapper = if regex_mode && whole_word {
            crate::search::compile_whole_word_wrapper(&base, !case_sensitive)
        } else {
            None
        };
        Some((re, whole_wrapper))
    }

    fn whole_wrapper_spans(content: &str, wrapper: &Regex) -> Vec<(usize, usize)> {
        let mut spans = Vec::new();
        let mut search_from = 0usize;
        while search_from <= content.len() {
            let Some(caps) = wrapper.captures_at(content, search_from) else {
                break;
            };
            let Some(base) = caps.get(1) else {
                break;
            };
            if base.end() > base.start() {
                spans.push((base.start(), base.end()));
            }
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
        spans
    }

    fn text_matches(content: &str, config: &Map<String, Value>) -> bool {
        let Some((re, whole_wrapper)) = text_matcher(config) else {
            return false;
        };
        if let Some(wrapper) = whole_wrapper {
            return wrapper.is_match(content);
        }
        let whole_word = config_bool(config, "wholeWord");
        let matched = re
            .find_iter(content)
            .any(|matched| !whole_word || word_boundary_ok(content, matched.start(), matched.end()));
        matched
    }

    fn render_highlight(content: &str, config: &Map<String, Value>) -> (Vec<StyleSegment>, Option<RowStyleTokens>) {
        let Some((re, whole_wrapper)) = text_matcher(config) else {
            return (Vec::new(), None);
        };
        let color = config_str(config, "color").unwrap_or("#3b82f6");
        let opacity = config_u32(config, "opacity", 100);
        let is_search = config_bool(config, "isSearch");
        let whole_word = config_bool(config, "wholeWord");
        let token = highlight_style_token(color, opacity, is_search);
        let mut segments = Vec::new();
        let spans: Vec<(usize, usize)> = if let Some(wrapper) = &whole_wrapper {
            whole_wrapper_spans(content, wrapper)
        } else {
            re.find_iter(content)
                .filter(|matched| {
                    !whole_word || word_boundary_ok(content, matched.start(), matched.end())
                })
                .map(|matched| (matched.start(), matched.end()))
                .collect()
        };
        for (start, end) in spans {
            if end > start {
                segments.push(StyleSegment { start, end, style_token: token.clone() });
            }
        }
        (segments, None)
    }

    fn render_rowtint(content: &str, config: &Map<String, Value>) -> (Vec<StyleSegment>, Option<RowStyleTokens>) {
        if !text_matches(content, config) {
            return (Vec::new(), None);
        }
        let color = config_str(config, "color").unwrap_or("#3b82f6");
        let token = rowtint_style_token(color, config.get("opacity"));
        (
            Vec::new(),
            Some(RowStyleTokens { background_token: Some(token), color_token: None }),
        )
    }

    fn render_level(content: &str, config: &Map<String, Value>) -> (Vec<StyleSegment>, Option<RowStyleTokens>) {
        let configured: Vec<String> = config
            .get("levels")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(Value::as_str)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_else(|| {
                ["ERROR", "WARN", "INFO", "DEBUG", "TRACE", "FATAL"]
                    .iter()
                    .map(|s| s.to_string())
                    .collect()
            });
        let fallback = config_str(config, "color").unwrap_or("#3b82f6");
        let mut segments = Vec::new();
        for level in configured {
            let color = match level.as_str() {
                "ERROR" | "WARN" | "INFO" | "DEBUG" | "TRACE" | "FATAL" => level_default_color(&level),
                _ => fallback,
            };
            let pattern = regex::escape(&level);
            let Ok(re) = RegexBuilder::new(&pattern).case_insensitive(true).build() else {
                continue;
            };
            let token = highlight_style_token(color, 100, false);
            for matched in re.find_iter(content) {
                if !word_boundary_ok(content, matched.start(), matched.end()) {
                    continue;
                }
                segments.push(StyleSegment { start: matched.start(), end: matched.end(), style_token: token.clone() });
            }
        }
        (segments, None)
    }

    fn render_json_structured(content: &str, config: &Map<String, Value>) -> (Vec<StyleSegment>, Option<RowStyleTokens>) {
        let trimmed = content.trim();
        if !trimmed.starts_with('{') {
            return (Vec::new(), None);
        }
        match serde_json::from_str::<Value>(trimmed) {
            Ok(Value::Object(_)) => {}
            _ => return (Vec::new(), None),
        }
        let key_color = config_str(config, "keyColor").unwrap_or("#3b82f6");
        let value_color = config_str(config, "valueColor").unwrap_or("#10b981");
        let pattern = r#""(?:\\.|[^"\\])*"|-?\d+(?:\.\d+)?(?:[eE][+-]?\d+)?|\btrue\b|\bfalse\b|\bnull\b"#;
        let Ok(re) = Regex::new(pattern) else {
            return (Vec::new(), None);
        };
        let key_token = highlight_style_token(key_color, 100, false);
        let value_token = highlight_style_token(value_color, 100, false);
        let mut segments = Vec::new();
        for matched in re.find_iter(content) {
            let token = matched.as_str();
            let is_key = if token.starts_with('"') {
                let mut cursor = matched.end();
                let bytes = content.as_bytes();
                while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
                    cursor += 1;
                }
                cursor < bytes.len() && bytes[cursor] == b':'
            } else {
                false
            };
            segments.push(StyleSegment {
                start: matched.start(),
                end: matched.end(),
                style_token: if is_key { key_token.clone() } else { value_token.clone() },
            });
        }
        (segments, None)
    }

    fn render_json_field_highlight(content: &str, config: &Map<String, Value>) -> (Vec<StyleSegment>, Option<RowStyleTokens>) {
        let field = config_str(config, "field").map(str::trim).unwrap_or("");
        if field.is_empty() {
            return (Vec::new(), None);
        }
        let operator = config_str(config, "operator").filter(|s| !s.is_empty()).unwrap_or("equals");
        if !matches!(operator, "equals" | "contains" | "regex" | "exists" | "gt" | "lt") {
            return (Vec::new(), None);
        }
        let value = match config.get("value") {
            Some(Value::String(s)) => s.clone(),
            Some(Value::Null) | None => String::new(),
            Some(other) => other.to_string(),
        };
        if operator != "exists" && value.is_empty() {
            return (Vec::new(), None);
        }
        let ignore_case = config_bool(config, "ignoreCase");
        let regex = if operator == "regex" {
            match Regex::new(&value) {
                Ok(re) => Some(re),
                Err(_) => return (Vec::new(), None),
            }
        } else {
            None
        };
        let number = if operator == "gt" || operator == "lt" {
            match parse_finite_f64(&value) {
                Some(n) => Some(n),
                None => return (Vec::new(), None),
            }
        } else {
            None
        };
        let trimmed = content.trim();
        if !trimmed.starts_with('{') {
            return (Vec::new(), None);
        }
        let Ok(parsed) = serde_json::from_str::<Value>(trimmed) else {
            return (Vec::new(), None);
        };
        if !parsed.is_object() {
            return (Vec::new(), None);
        }
        let found = resolve_field_ref(&parsed, field);
        let matched = match operator {
            "exists" => found.is_some(),
            _ => {
                let Some(actual) = found else {
                    return (Vec::new(), None);
                };
                match operator {
                    "equals" => equals_json_value(actual, &value, ignore_case),
                    "contains" => match actual {
                        Value::String(s) => {
                            if ignore_case {
                                s.to_lowercase().contains(&value.to_lowercase())
                            } else {
                                s.contains(&value)
                            }
                        }
                        _ => false,
                    },
                    "regex" => match (actual, &regex) {
                        (Value::String(s), Some(re)) => re.is_match(s),
                        _ => false,
                    },
                    "gt" | "lt" => match (actual, number) {
                        (Value::Number(n), Some(threshold)) => n
                            .as_f64()
                            .map(|v| if operator == "gt" { v > threshold } else { v < threshold })
                            .unwrap_or(false),
                        _ => false,
                    },
                    _ => false,
                }
            }
        };
        if !matched {
            return (Vec::new(), None);
        }
        let color = config_str(config, "color")
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("#ef4444");
        let token = rowtint_style_token(color, config.get("opacity"));
        (Vec::new(), Some(RowStyleTokens { background_token: Some(token), color_token: None }))
    }

    fn apply_layer(content: &str, kind: &str, config: &Map<String, Value>) -> (Vec<StyleSegment>, Option<RowStyleTokens>) {
        match kind {
            "HIGHLIGHT" => render_highlight(content, config),
            "ROWTINT" => render_rowtint(content, config),
            "LEVEL" => render_level(content, config),
            "JSON_STRUCTURED" => render_json_structured(content, config),
            "JSON_FIELD_HIGHLIGHT" => render_json_field_highlight(content, config),
            _ => (Vec::new(), None),
        }
    }

    pub fn render_line_content_legacy(
        line: u64,
        content: &str,
        layers: &[RenderLayer],
        json_lines: bool,
    ) -> RenderedRow {
        let mut segments = Vec::new();
        let mut row_style: Option<RowStyleTokens> = None;
        for layer in layers {
            if !layer.enabled || layer.is_system_managed {
                continue;
            }
            let (layer_segments, style) = apply_layer(content, &layer.kind, &layer.config);
            segments.extend(layer_segments);
            merge_row_style(&mut row_style, style);
        }
        if json_lines {
            let (json_segments, style) = render_json_structured(content, &Map::new());
            segments.extend(json_segments);
            merge_row_style(&mut row_style, style);
        }
        RenderedRow { line, segments, row_style }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layers::parse_layers;
    use crate::plan::compute_plan;
    use serde_json::json;

    fn layers_of(value: Value) -> Vec<RenderLayer> {
        parse_render_layers(&value).unwrap()
    }

    fn highlight_layer(config: Value) -> RenderLayer {
        layers_of(json!([{
            "id": "hl",
            "type": "HIGHLIGHT",
            "name": "hl",
            "enabled": true,
            "config": config,
        }]))
        .remove(0)
    }

    #[test]
    fn highlight_renderer_matches_reference_fixtures() {
        let layer = highlight_layer(json!({"query": "ERROR", "color": "#ff0000", "opacity": 80}));
        let rendered = render_line_content(0, "ERROR happened at step 5 ERROR", &[layer], false);
        assert_eq!(
            rendered.segments,
            vec![
                StyleSegment {
                    start: 0,
                    end: 5,
                    style_token: "highlight|#ff0000|80|0".into()
                },
                StyleSegment {
                    start: 25,
                    end: 30,
                    style_token: "highlight|#ff0000|80|0".into()
                },
            ]
        );
        assert_eq!(rendered.row_style, None);

        let case = highlight_layer(json!({"query": "error", "caseSensitive": true, "color": "#0f0"}));
        let rendered = render_line_content(0, "error ERROR", &[case], false);
        assert_eq!(rendered.segments.len(), 1);
        assert_eq!((rendered.segments[0].start, rendered.segments[0].end), (0, 5));

        let empty = highlight_layer(json!({"query": ""}));
        assert!(render_line_content(0, "content", &[empty], false).segments.is_empty());

        let regex = highlight_layer(json!({"query": "\\d+", "regex": true, "color": "#0ff"}));
        let rendered = render_line_content(0, "abc123def456", &[regex], false);
        assert_eq!(
            rendered.segments.iter().map(|s| s.start).collect::<Vec<_>>(),
            vec![3, 9]
        );

        let whole = highlight_layer(json!({"query": "cat", "wholeWord": true, "color": "#f00"}));
        let rendered = render_line_content(0, "cat scatter cat", &[whole], false);
        assert_eq!(
            rendered
                .segments
                .iter()
                .map(|s| (s.start, s.end))
                .collect::<Vec<_>>(),
            vec![(0, 3), (12, 15)]
        );
        let alt = highlight_layer(json!({"query": "foo|foobar", "regex": true, "wholeWord": true, "color": "#f00"}));
        let rendered = render_line_content(0, "foobar", &[alt], false);
        assert_eq!(
            rendered
                .segments
                .iter()
                .map(|s| (s.start, s.end))
                .collect::<Vec<_>>(),
            vec![(0, 6)],
            "整词正则应尝试更长的可行替代分支"
        );
    }

    #[test]
    fn rowtint_renderer_and_opacity_tokens() {
        let layer = layers_of(json!([{
            "id": "rt",
            "type": "ROWTINT",
            "name": "rt",
            "enabled": true,
            "config": {"query": "ERROR", "color": "#00ff00"}
        }]))
        .remove(0);
        let hit = render_line_content(0, "something ERROR here", &[layer.clone()], false);
        assert!(hit.segments.is_empty());
        assert_eq!(
            hit.row_style.unwrap().background_token.as_deref(),
            Some("rowtint|#00ff00|20")
        );
        let miss = render_line_content(0, "no match here", &[layer], false);
        assert!(miss.row_style.is_none());

        assert_eq!(normalize_tint_opacity(None), 20);
        assert_eq!(normalize_tint_opacity(Some(&json!("150"))), 100);
        assert_eq!(normalize_tint_opacity(Some(&json!(-10))), 0);
        assert_eq!(normalize_tint_opacity(Some(&json!("abc"))), 20);
    }

    #[test]
    fn level_renderer_uses_default_or_configured_levels() {
        let layer = layers_of(json!([{
            "id": "lv",
            "type": "LEVEL",
            "name": "lv",
            "enabled": true,
            "config": {}
        }]))
        .remove(0);
        let rendered = render_line_content(0, "ERROR boom WARN slow", &[layer], false);
        let tokens: Vec<_> = rendered
            .segments
            .iter()
            .map(|s| (s.start, s.end, s.style_token.as_str()))
            .collect();
        assert_eq!(
            tokens,
            vec![
                (0, 5, "highlight|#ef4444|100|0"),
                (11, 15, "highlight|#f59e0b|100|0"),
            ]
        );

        let configured = layers_of(json!([{
            "id": "lv",
            "type": "LEVEL",
            "name": "lv",
            "enabled": true,
            "config": {"levels": ["FATAL"], "color": "#123"}
        }]))
        .remove(0);
        let rendered = render_line_content(0, "ERROR FATAL", &[configured], false);
        assert_eq!(rendered.segments.len(), 1);
        assert_eq!(
            (rendered.segments[0].start, rendered.segments[0].end),
            (6, 11)
        );
        assert_eq!(rendered.segments[0].style_token, "highlight|#dc2626|100|0");
    }

    #[test]
    fn json_structured_and_json_field_highlight_renderers() {
        let content = r#"{"level":"ERROR","count":2,"ok":true}"#;
        let layer = layers_of(json!([{
            "id": "js",
            "type": "JSON_STRUCTURED",
            "name": "js",
            "enabled": true,
            "config": {}
        }]))
        .remove(0);
        let rendered = render_line_content(0, content, &[layer.clone()], false);
        let tokens: Vec<_> = rendered
            .segments
            .iter()
            .map(|s| (&content[s.start..s.end], s.style_token.as_str()))
            .collect();
        assert_eq!(
            tokens,
            vec![
                ("\"level\"", "highlight|#3b82f6|100|0"),
                ("\"ERROR\"", "highlight|#10b981|100|0"),
                ("\"count\"", "highlight|#3b82f6|100|0"),
                ("2", "highlight|#10b981|100|0"),
                ("\"ok\"", "highlight|#3b82f6|100|0"),
                ("true", "highlight|#10b981|100|0"),
            ]
        );
        // 非法 JSON/数组不产生段
        assert!(render_line_content(0, "not json", &[layer.clone()], false)
            .segments
            .is_empty());
        assert!(render_line_content(0, "[1,2]", &[layer], false)
            .segments
            .is_empty());

        let field_layer = layers_of(json!([{
            "id": "jf",
            "type": "JSON_FIELD_HIGHLIGHT",
            "name": "jf",
            "enabled": true,
            "config": {"field": "level", "operator": "equals", "value": "ERROR", "color": "#f00", "opacity": 50}
        }]))
        .remove(0);
        let rendered = render_line_content(0, content, &[field_layer.clone()], false);
        assert_eq!(
            rendered.row_style.unwrap().background_token.as_deref(),
            Some("rowtint|#f00|50")
        );
        assert!(render_line_content(0, "{\"level\":\"INFO\"}", &[field_layer.clone()], false)
            .row_style
            .is_none());
        assert!(render_line_content(0, "not json", &[field_layer], false)
            .row_style
            .is_none());
    }

    #[test]
    fn folder_cascade_and_system_managed_layers_are_respected() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.log");
        std::fs::write(&path, "ERROR one\nINFO two\n").unwrap();
        let raw = json!([
            {"id": "folder", "type": "FOLDER", "name": "f", "enabled": false, "config": {}},
            {
                "id": "child", "type": "HIGHLIGHT", "name": "h", "enabled": true,
                "groupId": "folder", "config": {"query": "ERROR", "color": "#ff0000"}
            },
            {
                "id": "sys", "type": "HIGHLIGHT", "name": "sys", "enabled": true,
                "isSystemManaged": true, "config": {"query": "ERROR", "color": "#00ff00"}
            },
            {
                "id": "active", "type": "ROWTINT", "name": "rt", "enabled": true,
                "config": {"query": "INFO", "color": "#0000ff"}
            }
        ]);
        let layers = layers_of(raw);
        assert!(layers.iter().all(|l| l.id != "child" && l.id != "sys"));
        let rendered = render_line_content(0, "ERROR one", &layers, false);
        assert!(rendered.segments.is_empty());
        let rendered = render_line_content(1, "INFO two", &layers, false);
        assert_eq!(
            rendered.row_style.unwrap().background_token.as_deref(),
            Some("rowtint|#0000ff|20")
        );
    }

    #[test]
    fn unicode_whole_word_boundaries_match_filter_semantics() {
        let highlight = highlight_layer(
            json!({"query": "ERROR", "wholeWord": true, "color": "#f00"}),
        );
        assert!(
            render_line_content(0, "发生ERROR报错", &[highlight.clone()], false)
                .segments
                .is_empty(),
            "中文词内的 ERROR 不是整词，不应高亮"
        );
        let bounded = render_line_content(0, "，ERROR！", &[highlight], false);
        assert_eq!(
            bounded
                .segments
                .iter()
                .map(|s| (s.start, s.end))
                .collect::<Vec<_>>(),
            vec![(3, 8)],
            "全角标点属于非词边界，整词应高亮"
        );

        let level = layers_of(json!([{
            "id": "lv",
            "type": "LEVEL",
            "name": "lv",
            "enabled": true,
            "config": {}
        }]))
        .remove(0);
        assert!(
            render_line_content(0, "错误ERROR报错", &[level.clone()], false)
                .segments
                .is_empty(),
            "中文词内的 ERROR 不应触发 LEVEL 渲染"
        );
        assert!(!render_line_content(0, "，ERROR！", &[level], false)
            .segments
            .is_empty());
    }

    #[test]
    fn visible_window_render_matches_unified_crlf_and_truncation_contract() {
        let dir = tempfile::tempdir().unwrap();
        let long_path = dir.path().join("long.log");
        std::fs::write(&long_path, format!("{} ERROR\r\n", "x".repeat(11_000))).unwrap();
        let source = SourceFile::open(&long_path, &long_path, false, None, 1).unwrap();
        let transform_layers = parse_layers(&json!([])).unwrap();
        let plan = compute_plan(&source, &transform_layers, None, None).unwrap();
        let render_layers = layers_of(json!([{
            "id": "hl",
            "type": "HIGHLIGHT",
            "name": "hl",
            "enabled": true,
            "config": {"query": "ERROR", "color": "#ff0000"}
        }]));
        let rows = render_visible_rows(
            &source,
            &plan,
            0,
            1,
            &transform_layers,
            &render_layers,
            false,
        )
        .unwrap();
        assert!(
            rows[0].segments.is_empty(),
            "10k 字节截断后 ERROR 不可见，段偏移不得超出截断文本: {:?}",
            rows[0].segments
        );

        let crlf_path = dir.path().join("crlf.log");
        std::fs::write(&crlf_path, "alpha\r\n").unwrap();
        let crlf_source = SourceFile::open(&crlf_path, &crlf_path, false, None, 2).unwrap();
        let crlf_plan = compute_plan(&crlf_source, &transform_layers, None, None).unwrap();
        let crlf_layers = layers_of(json!([{
            "id": "cr",
            "type": "HIGHLIGHT",
            "name": "cr",
            "enabled": true,
            "config": {"query": "\\r", "regex": true, "color": "#00ff00"}
        }]));
        let rows = render_visible_rows(
            &crlf_source,
            &crlf_plan,
            0,
            1,
            &transform_layers,
            &crlf_layers,
            false,
        )
        .unwrap();
        assert!(
            rows[0].segments.is_empty(),
            "渲染前必须移除 CR，不得按 \\r 匹配: {:?}",
            rows[0].segments
        );
    }

    #[test]
    fn clean_and_truncate_line_shared_contract_handles_utf8_crlf_and_marker_toggle() {
        assert_eq!(
            clean_and_truncate_line("alpha\r\nbeta\n", 100, true),
            "alpha beta "
        );
        let truncated = clean_and_truncate_line("中".repeat(4000).as_str(), 10_000, true);
        assert_eq!(truncated, format!("{}... [truncated]", "中".repeat(3333)));
        let plain = clean_and_truncate_line("中".repeat(4000).as_str(), 10_000, false);
        assert_eq!(plain, "中".repeat(3333));
        assert_eq!(clean_and_truncate_line("", 10_000, true), "");
    }

    #[test]
    fn visible_window_render_only_touches_selected_lines_and_applies_transforms() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("view.log");
        std::fs::write(&path, "keep ERROR payload\nskip ERROR payload\nkeep INFO payload\n").unwrap();
        let source = SourceFile::open(&path, &path, false, None, 1).unwrap();
        let layers_value = json!([
            {"id": "f", "type": "FILTER", "name": "f", "enabled": true, "config": {"query": "keep"}},
            {"id": "r", "type": "REPLACE", "name": "r", "enabled": true, "config": {"find": "payload", "replace": "data"}},
            {"id": "hl", "type": "HIGHLIGHT", "name": "hl", "enabled": true, "config": {"query": "ERROR", "color": "#ff0000"}}
        ]);
        let transform_layers = parse_layers(&layers_value).unwrap();
        let plan = compute_plan(&source, &transform_layers, None, None).unwrap();
        let render_layers = layers_of(layers_value);
        let rows = render_visible_rows(&source, &plan, 0, 1, &transform_layers, &render_layers, false)
            .unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].line, 0);
        assert_eq!(rows[0].segments.len(), 1);
        assert_eq!(
            &"keep ERROR data"[rows[0].segments[0].start..rows[0].segments[0].end],
            "ERROR"
        );
        // 只请求第 2 个可见行时返回物理行 2
        let rows = render_visible_rows(&source, &plan, 1, 5, &transform_layers, &render_layers, false)
            .unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].line, 2);
    }

    #[test]
    fn render_plan_matches_legacy_reference_across_types_combinations_and_edges() {
        let layer_sets: Vec<(&str, Value)> = vec![
            ("highlight-literal", json!([
                {"id":"h","type":"HIGHLIGHT","enabled":true,"config":{"query":"ERROR","color":"#ff0000","opacity":80}}
            ])),
            ("highlight-pattern-fallback", json!([
                {"id":"h","type":"HIGHLIGHT","enabled":true,"config":{"query":"","pattern":"Database","isSearch":true,"color":"#123456","opacity":"150"}}
            ])),
            ("highlight-regex", json!([
                {"id":"h","type":"HIGHLIGHT","enabled":true,"config":{"query":"ERROR|FATAL","regex":true,"color":"#0f0"}}
            ])),
            ("highlight-case-sensitive", json!([
                {"id":"h","type":"HIGHLIGHT","enabled":true,"config":{"query":"error","caseSensitive":true,"color":"#0ff"}}
            ])),
            ("highlight-whole-word", json!([
                {"id":"h","type":"HIGHLIGHT","enabled":true,"config":{"query":"ERROR","wholeWord":true,"color":"#f00"}}
            ])),
            ("highlight-regex-whole", json!([
                {"id":"h","type":"HIGHLIGHT","enabled":true,"config":{"query":"foo|foobar","regex":true,"wholeWord":true,"color":"#f00"}}
            ])),
            ("highlight-invalid-regex", json!([
                {"id":"h","type":"HIGHLIGHT","enabled":true,"config":{"query":"(","regex":true,"color":"#f00"}}
            ])),
            ("highlight-empty", json!([{"id":"h","type":"HIGHLIGHT","enabled":true,"config":{}}])),
            ("highlight-opacity-invalid", json!([
                {"id":"h","type":"HIGHLIGHT","enabled":true,"config":{"query":"ERROR","opacity":"bad","color":" #abc "}}
            ])),
            ("rowtint", json!([
                {"id":"r","type":"ROWTINT","enabled":true,"config":{"query":"ERROR","color":"#00ff00"}}
            ])),
            ("rowtint-opacity", json!([
                {"id":"r","type":"ROWTINT","enabled":true,"config":{"query":"PATTERN","pattern":"Database","color":"#00ff00","opacity":"150"}}
            ])),
            ("rowtint-invalid", json!([
                {"id":"r","type":"ROWTINT","enabled":true,"config":{"query":"(","regex":true,"color":"#00ff00"}}
            ])),
            ("level-default", json!([
                {"id":"l","type":"LEVEL","enabled":true,"config":{}}
            ])),
            ("level-custom-mixed", json!([
                {"id":"l","type":"LEVEL","enabled":true,"config":{"levels":["FATAL","error","E+R","", 3, "WARN", "WARN"],"color":"#123456","opacity":5}}
            ])),
            ("level-non-array", json!([
                {"id":"l","type":"LEVEL","enabled":true,"config":{"levels":"bad","color":"#654321"}}
            ])),
            ("json-structured", json!([
                {"id":"j","type":"JSON_STRUCTURED","enabled":true,"config":{"keyColor":"#123456","valueColor":"#abcdef"}}
            ])),
            ("json-structured-default", json!([{"id":"j","type":"JSON_STRUCTURED","enabled":true,"config":{}}])),
            ("json-field-equals", json!([
                {"id":"jf","type":"JSON_FIELD_HIGHLIGHT","enabled":true,"config":{"field":"level","operator":"equals","value":"ERROR","color":"#f00","opacity":40}}
            ])),
            ("json-field-contains-ignore-case", json!([
                {"id":"jf","type":"JSON_FIELD_HIGHLIGHT","enabled":true,"config":{"field":"message","operator":"contains","value":"FAILED","ignoreCase":true,"color":"#0f0"}}
            ])),
            ("json-field-regex", json!([
                {"id":"jf","type":"JSON_FIELD_HIGHLIGHT","enabled":true,"config":{"field":"message","operator":"regex","value":"user_id=\\d+","color":"#00f"}}
            ])),
            ("json-field-exists", json!([
                {"id":"jf","type":"JSON_FIELD_HIGHLIGHT","enabled":true,"config":{"field":"user.id","operator":"exists","color":"#00f"}}
            ])),
            ("json-field-array-path", json!([
                {"id":"jf","type":"JSON_FIELD_HIGHLIGHT","enabled":true,"config":{"field":"items.1.id","operator":"gt","value":"1","color":"#00f"}}
            ])),
            ("json-field-literal-dot", json!([
                {"id":"jf","type":"JSON_FIELD_HIGHLIGHT","enabled":true,"config":{"field":"a.b","operator":"equals","value":"2","color":"#00f"}}
            ])),
            ("json-field-invalid-configs", json!([
                {"id":"j1","type":"JSON_FIELD_HIGHLIGHT","enabled":true,"config":{"field":"   ","operator":"equals","value":"x"}},
                {"id":"j2","type":"JSON_FIELD_HIGHLIGHT","enabled":true,"config":{"field":"level","operator":"unknown","value":"x"}},
                {"id":"j3","type":"JSON_FIELD_HIGHLIGHT","enabled":true,"config":{"field":"level","operator":"equals","value":""}},
                {"id":"j4","type":"JSON_FIELD_HIGHLIGHT","enabled":true,"config":{"field":"level","operator":"regex","value":"("}},
                {"id":"j5","type":"JSON_FIELD_HIGHLIGHT","enabled":true,"config":{"field":"count","operator":"gt","value":"NaN"}}
            ])),
            ("disabled-and-unknown", json!([
                {"id":"d","type":"HIGHLIGHT","enabled":false,"config":{"query":"ERROR","color":"#f00"}},
                {"id":"u","type":"FILTER","enabled":true,"config":{"query":"ERROR"}},
                {"id":"h","type":"HIGHLIGHT","enabled":true,"config":{"query":"ERROR","color":"#f00"}}
            ])),
            ("folder-cascade-and-system", json!([
                {"id":"folder","type":"FOLDER","enabled":false,"config":{}},
                {"id":"child","type":"HIGHLIGHT","enabled":true,"groupId":"folder","config":{"query":"ERROR","color":"#f00"}},
                {"id":"sys","type":"HIGHLIGHT","enabled":true,"isSystemManaged":true,"config":{"query":"ERROR","color":"#0f0"}},
                {"id":"h","type":"ROWTINT","enabled":true,"config":{"query":"INFO","color":"#00f"}}
            ])),
            ("combined-order", json!([
                {"id":"h1","type":"HIGHLIGHT","enabled":true,"config":{"query":"ERROR","color":"#f00","opacity":50}},
                {"id":"r","type":"ROWTINT","enabled":true,"config":{"query":"FATAL","color":"#0f0","opacity":30}},
                {"id":"l","type":"LEVEL","enabled":true,"config":{}},
                {"id":"j","type":"JSON_STRUCTURED","enabled":true,"config":{}},
                {"id":"jf","type":"JSON_FIELD_HIGHLIGHT","enabled":true,"config":{"field":"level","operator":"equals","value":"ERROR","color":"#00f","opacity":70}},
                {"id":"h2","type":"HIGHLIGHT","enabled":true,"config":{"query":"failed","color":"#abc","isSearch":true}}
            ])),
        ];
        let manual_disabled = {
            let mut layer = highlight_layer(json!({"query":"ERROR","color":"#f00"}));
            layer.enabled = false;
            vec![layer.clone(), layer]
        };
        let lines = vec![
            "ERROR happened at step 5 ERROR",
            "error ERROR",
            "FATAL [INFO] WARN DEBUG TRACE ERROR",
            "cat scatter cat foobar foo",
            "发生ERROR报错 ，ERROR！",
            "plain line",
            "{\"level\":\"ERROR\",\"count\":2,\"ok\":true,\"message\":\"Database failed user_id=42\",\"user\":{\"id\":7},\"items\":[{\"id\":1},{\"id\":2}],\"a.b\":2}",
            "{\"level\":\"INFO\",\"nested\":{\"x\":\"\\\\\"quoted\\\"\"},\"sci\":1.2e3,\"n\":null,\"f\":false}",
            "[1,2,3]",
            "not json",
            "   {\"level\":\"ERROR\"}  ",
            "alpha\r\nbeta",
            "",
        ];
        for (name, value) in &layer_sets {
            let layers = layers_of(value.clone());
            for json_lines in [false, true] {
                for (idx, line) in lines.iter().enumerate() {
                    let expected = legacy_reference::render_line_content_legacy(idx as u64, line, &layers, json_lines);
                    let actual = RenderPlan::compile(&layers, json_lines).render_line(idx as u64, line);
                    assert_eq!(actual, expected, "set={name} json_lines={json_lines} line={idx:?} content={line:?}");
                }
            }
        }
        for json_lines in [false, true] {
            for (idx, line) in lines.iter().enumerate() {
                let expected = legacy_reference::render_line_content_legacy(idx as u64, line, &manual_disabled, json_lines);
                let actual = RenderPlan::compile(&manual_disabled, json_lines).render_line(idx as u64, line);
                assert_eq!(actual, expected, "manual-disabled json_lines={json_lines} line={idx}");
            }
        }
    }

    #[test]
    fn render_visible_rows_compiles_plans_once_per_window() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("view.log");
        std::fs::write(&path, "keep ERROR payload\nkeep INFO payload\nkeep ERROR payload\n").unwrap();
        let source = SourceFile::open(&path, &path, false, None, 1).unwrap();
        let layers_value = json!([
            {"id":"t","type":"REPLACE","name":"r","enabled":true,"config":{"find":"payload","replace":"data"}},
            {"id":"h","type":"HIGHLIGHT","name":"h","enabled":true,"config":{"query":"ERROR","color":"#ff0000"}}
        ]);
        let transform_layers = parse_layers(&layers_value).unwrap();
        let plan = compute_plan(&source, &transform_layers, None, None).unwrap();
        let render_layers = layers_of(layers_value);
        crate::layers::test_hook::reset_transform_plan_compiles();
        test_hook::reset_render_plan_compiles();
        let rows = render_visible_rows(&source, &plan, 0, 3, &transform_layers, &render_layers, false)
            .unwrap();
        assert_eq!(rows.len(), 3);
        assert_eq!(test_hook::render_plan_compiles(), 1, "窗口渲染只编译一次 RenderPlan");
        assert_eq!(crate::layers::test_hook::transform_plan_compiles(), 1, "窗口渲染只编译一次 TransformPlan");
        assert_eq!(rows[0].segments.len(), 1);
        // 兼容入口单行调用仍可编译并保持输出
        let direct = render_line_content(0, "ERROR", &render_layers, false);
        assert_eq!(direct.segments.len(), 1);
        assert_eq!(test_hook::render_plan_compiles(), 2);
    }

    #[test]
    fn render_visible_rows_matches_reference_for_filtered_sparse_and_edge_windows() {
        let mut content = String::new();
        for i in 0..1800u32 {
            if i % 6 == 0 {
                content.push_str(&format!("keep ERROR row={i} payload\n"));
            } else {
                content.push_str(&format!("hidden INFO row={i} payload\n"));
            }
        }
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sparse-view.log");
        std::fs::write(&path, content).unwrap();
        let source = SourceFile::open(&path, &path, false, None, 1).unwrap();
        let layers_value = json!([
            {"id":"f","type":"FILTER","name":"f","enabled":true,"config":{"query":"keep"}},
            {"id":"t","type":"REPLACE","name":"t","enabled":true,"config":{"find":"payload","replace":"data"}},
            {"id":"h","type":"HIGHLIGHT","name":"h","enabled":true,"config":{"query":"ERROR","color":"#ff0000"}}
        ]);
        let transform_layers = parse_layers(&layers_value).unwrap();
        let plan = compute_plan(&source, &transform_layers, None, None).unwrap();
        let render_layers = layers_of(layers_value);
        let transform_plan = TransformPlan::compile(&transform_layers);
        let render_plan = RenderPlan::compile(&render_layers, false);
        let reference = |start_visual: u64, count: usize| -> Vec<RenderedRow> {
            if count == 0 {
                return Vec::new();
            }
            let visible_len = match &plan.visible {
                Some(bitmap) => bitmap.count(),
                None => source.line_count(),
            };
            if start_visual >= visible_len {
                return Vec::new();
            }
            let end = (start_visual + count as u64).min(visible_len);
            let mut rows = Vec::new();
            for visual in start_visual..end {
                let physical = match &plan.visible {
                    Some(bitmap) => match bitmap.select(visual) {
                        Some(line) => line,
                        None => continue,
                    },
                    None => visual,
                };
                let Some(raw) = source.read_physical(physical) else {
                    continue;
                };
                let text = prepare_visible_line_text(&raw, &transform_plan);
                rows.push(render_line_with_plan(physical, &text, &render_plan));
            }
            rows
        };
        let cases = [
            (0u64, 100usize),
            (7, 100),
            (plan.visible_len.saturating_sub(10), 100),
            (plan.visible_len, 5),
            (0, 0),
            (0, plan.visible_len as usize + 50),
        ];
        for (start, count) in cases {
            let expected = reference(start, count);
            let actual = render_visible_rows(
                &source,
                &plan,
                start,
                count,
                &transform_layers,
                &render_layers,
                false,
            )
            .unwrap();
            assert_eq!(actual, expected, "start={start} count={count}");
        }
        let all_visible = render_visible_rows(
            &source,
            &plan,
            0,
            plan.visible_len as usize,
            &transform_layers,
            &render_layers,
            false,
        )
        .unwrap();
        assert_eq!(all_visible.len() as u64, plan.visible_len);
        assert!(all_visible.iter().all(|row| row.segments.len() == 1));
    }

    #[test]
    fn render_plan_skips_disabled_layers_and_empty_plan_is_noop() {
        let empty = RenderPlan::compile(&[], false);
        assert!(empty.is_empty());
        let rendered = empty.render_line(0, "anything");
        assert!(rendered.segments.is_empty());
        assert_eq!(rendered.row_style, None);
        let disabled = {
            let mut layer = highlight_layer(json!({"query":"ERROR"}));
            layer.enabled = false;
            vec![layer]
        };
        let plan = RenderPlan::compile(&disabled, false);
        assert!(plan.is_empty());
        let rendered = render_line_content(0, "ERROR", &disabled, false);
        assert!(rendered.segments.is_empty());
        assert_eq!(rendered.row_style, None);
    }
}

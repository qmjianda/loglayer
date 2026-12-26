//! 语义对拍 harness：用独立参考扫描校验搜索/过滤/时间/JSON/编码/渲染段。
//! 失败时输出明确 case diff；作为 CI 回归用例随 `cargo test --workspace` 运行。

use loglayer_core::layers::{parse_layers, parse_search_config};
use loglayer_core::plan::{compute_plan, ViewPlan};
use loglayer_core::render::{parse_render_layers, render_line_content};
use loglayer_core::search::{search_lines_bitmap, LineMatcher};
use loglayer_core::source::SourceFile;
use loglayer_core::time_index::build_chunk_time_summaries;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::sync::Arc;

fn assert_same<T: PartialEq + std::fmt::Debug>(case: &str, expected: T, actual: T) {
    if expected != actual {
        panic!(
            "semantic parity diff [{case}]:\nexpected: {expected:#?}\nactual:   {actual:#?}"
        );
    }
}

const LINES: &[&str] = &[
    "2024-01-15 10:00:01 INFO boot started user=alice",
    "2024-01-15 10:01:00 ERROR timeout service=api",
    "2024-01-15 10:02:00 WARN retry service=api",
    "2024-01-15 10:03:00 ERROR fatal service=db",
    "2024-01-15 10:04:00 INFO healthy",
    "2024-01-15 10:05:00 ERROR boundary",
    "2024-01-15 10:06:00 DEBUG trace",
    "{\"level\":\"ERROR\",\"service\":\"api\",\"retries\":3,\"tags\":[\"a\",\"b\"]}",
    "{\"level\":\"INFO\",\"service\":\"db\",\"retries\":0,\"ok\":true}",
    "missing timestamp but ERROR, needle marker",
    "中文日志 错误 ERROR 中文",
];

fn reference_filter_lines(layers: &[(&str, Value)]) -> Vec<u64> {
    let mut out = Vec::new();
    for (idx, line) in LINES.iter().enumerate() {
        let mut ok = true;
        for (kind, config) in layers {
            match *kind {
                "FILTER" => {
                    let query = config["query"].as_str().unwrap();
                    let case_sensitive = config["caseSensitive"].as_bool().unwrap_or(false);
                    let invert = config["invert"].as_bool().unwrap_or(false);
                    let hit = if case_sensitive {
                        line.contains(query)
                    } else {
                        line.to_lowercase().contains(&query.to_lowercase())
                    };
                    if invert {
                        ok &= !hit;
                    } else {
                        ok &= hit;
                    }
                }
                "LEVEL" => {
                    let levels: Vec<String> = config["levels"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|v| v.as_str().unwrap().to_string())
                        .collect();
                    let upper = line.to_uppercase();
                    let hit = levels.iter().any(|level| {
                        let token = level.to_uppercase();
                        upper
                            .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                            .any(|part| part == token)
                    });
                    ok &= hit;
                }
                "RANGE" => {
                    let start = config["start"].as_i64().unwrap() as u64;
                    let end = config["end"].as_i64().unwrap() as u64;
                    let one_based = idx as u64 + 1;
                    ok &= one_based >= start && one_based <= end;
                }
                "JSON_FIELD" => {
                    let field = config["field"].as_str().unwrap();
                    let operator = config["operator"].as_str().unwrap();
                    let value = config["value"].as_str().unwrap_or("");
                    let parsed: Option<Value> = serde_json::from_str(line).ok();
                    let found = parsed.as_ref().and_then(|v| v.get(field)).cloned();
                    let hit = match operator {
                        "exists" => found.is_some(),
                        "equals" => found.as_ref().map(|v| match v {
                            Value::String(s) => s == value,
                            other => other.to_string().trim_matches('"') == value,
                        }).unwrap_or(false),
                        "contains" => found.as_ref().and_then(Value::as_str).map(|s| s.contains(value)).unwrap_or(false),
                        "gt" => found.as_ref().and_then(Value::as_f64).zip(value.parse::<f64>().ok()).map(|(a,b)| a>b).unwrap_or(false),
                        "lt" => found.as_ref().and_then(Value::as_f64).zip(value.parse::<f64>().ok()).map(|(a,b)| a<b).unwrap_or(false),
                        _ => false,
                    };
                    ok &= hit;
                }
                "TIME_RANGE_FILTER" => {
                    let start = config["start_time"].as_str().unwrap();
                    let end = config["end_time"].as_str().unwrap();
                    let ts = line.get(0..19);
                    let hit = ts
                        .map(|t| t >= start && t <= end)
                        .unwrap_or(false);
                    ok &= hit;
                }
                _ => {}
            }
        }
        if ok {
            out.push(idx as u64);
        }
    }
    out
}

fn engine_plan(source: &SourceFile, layers: &Value, search: Option<Value>) -> loglayer_core::plan::PlanResult {
    let layers = parse_layers(layers).unwrap();
    let search = parse_search_config(search.as_ref()).unwrap();
    ViewPlan::new(layers, search).evaluate(source, None).unwrap()
}

fn bitmap_set(plan: &loglayer_core::plan::PlanResult, dim: u64) -> Vec<u64> {
    match &plan.visible {
        Some(bitmap) => bitmap.iter().collect(),
        None => (0..dim).collect(),
    }
}

#[test]
fn search_parity_literal_case_wholeword_regex_and_unicode() {
    let content = LINES.join("\n");
    let source = SourceFile::from_memory("parity.log", content.into_bytes(), None, 1).unwrap();
    for (query, regex, case_sensitive, whole_word, invert) in [
        ("ERROR", false, true, false, false),
        ("error", false, false, false, false),
        ("ERROR", false, false, true, false),
        ("ERROR", false, true, true, true),
        ("ERROR|WARN", true, true, false, false),
        ("中文", false, false, false, false),
        ("missing needle", false, false, true, false),
    ] {
        let case = format!("search q={query} re={regex} cs={case_sensitive} ww={whole_word} inv={invert}");
        let matcher = LineMatcher::compile(query, regex, case_sensitive, whole_word, invert).unwrap();
        let actual: Vec<u64> = search_lines_bitmap(&source, &matcher, 0, None)
            .unwrap()
            .iter()
            .collect();
        let expected: Vec<u64> = (0..LINES.len() as u64)
            .filter(|&idx| {
                let line = LINES[idx as usize];
                let hay = if case_sensitive { line.to_string() } else { line.to_lowercase() };
                let needle = if case_sensitive { query.to_string() } else { query.to_lowercase() };
                let hit = if regex {
                    regex::RegexBuilder::new(query)
                        .case_insensitive(!case_sensitive)
                        .build()
                        .unwrap()
                        .is_match(line)
                } else if whole_word {
                    let is_word = |c: char| c.is_ascii_alphanumeric() || c == '_';
                    let boundary_ok = |start: usize, end: usize, text: &str| {
                        let before = text[..start].chars().next_back();
                        let after = text[end..].chars().next();
                        !before.map(is_word).unwrap_or(false) && !after.map(is_word).unwrap_or(false)
                    };
                    if case_sensitive {
                        line.match_indices(query)
                            .any(|(pos, m)| boundary_ok(pos, pos + m.len(), line))
                    } else {
                        hay.match_indices(&needle)
                            .any(|(pos, m)| boundary_ok(pos, pos + m.len(), &hay))
                    }
                } else {
                    hay.contains(&needle)
                };
                if invert { !hit } else { hit }
            })
            .collect();
        assert_same(&case, expected, actual);
    }
}

#[test]
fn filter_time_json_and_and_combination_parity() {
    let content = LINES.join("\n");
    let source = SourceFile::from_memory("parity.log", content.into_bytes(), None, 1).unwrap();

    let cases: Vec<(&str, Vec<(&str, Value)>)> = vec![
        ("filter-error", vec![("FILTER", json!({"query":"error","regex":false,"caseSensitive":false}))]),
        ("filter-invert-cs", vec![("FILTER", json!({"query":"ERROR","regex":false,"caseSensitive":true,"invert":true}))]),
        ("level-error-warn", vec![("LEVEL", json!({"levels":["ERROR","WARN"]}))]),
        ("range-2-5", vec![("RANGE", json!({"start":2,"end":5}))]),
        ("json-equals", vec![("JSON_FIELD", json!({"field":"level","operator":"equals","value":"ERROR"}))]),
        ("json-contains", vec![("JSON_FIELD", json!({"field":"service","operator":"contains","value":"a"}))]),
        ("json-exists", vec![("JSON_FIELD", json!({"field":"tags","operator":"exists","value":""}))]),
        ("json-gt", vec![("JSON_FIELD", json!({"field":"retries","operator":"gt","value":"1"}))]),
        ("time-range", vec![("TIME_RANGE_FILTER", json!({
            "start_time":"2024-01-15 10:00:00","end_time":"2024-01-15 10:05:00",
            "time_format":"auto","exclude_outside_range":true
        }))]),
        ("and-combo", vec![
            ("FILTER", json!({"query":"ERROR","regex":false,"caseSensitive":true})),
            ("LEVEL", json!({"levels":["ERROR"]})),
            ("RANGE", json!({"start":1,"end":7})),
            ("TIME_RANGE_FILTER", json!({
                "start_time":"2024-01-15 10:00:00","end_time":"2024-01-15 10:07:00",
                "time_format":"auto","exclude_outside_range":true
            })),
        ]),
    ];

    for (case, specs) in cases {
        let layers: Value = Value::Array(
            specs
                .iter()
                .enumerate()
                .map(|(i, (kind, config))| {
                    json!({
                        "id": format!("l{i}"),
                        "type": kind,
                        "name": kind,
                        "enabled": true,
                        "config": config,
                    })
                })
                .collect(),
        );
        let plan = engine_plan(&source, &layers, None);
        let actual = bitmap_set(&plan, LINES.len() as u64);
        let expected = reference_filter_lines(&specs);
        assert_same(case, expected, actual);
    }
}

#[test]
fn filter_search_combination_and_boolean_ops_parity() {
    let content = LINES.join("\n");
    let source = SourceFile::from_memory("parity.log", content.into_bytes(), None, 1).unwrap();
    let layers = json!([
        {"id":"l0","type":"LEVEL","name":"l0","enabled":true,"config":{"levels":["ERROR"]}}
    ]);
    let filter_base = reference_filter_lines(&[("LEVEL", json!({"levels":["ERROR"]}))]);

    for mode in ["highlight", "filter"] {
        let search = json!({"query":"api","regex":false,"caseSensitive":false,"wholeWord":false,"mode":mode});
        let plan = engine_plan(&source, &layers, Some(search));
        let actual = bitmap_set(&plan, LINES.len() as u64);
        let match_hits: BTreeSet<u64> = (0..LINES.len() as u64)
            .filter(|&i| LINES[i as usize].to_lowercase().contains("api"))
            .collect();
        let expected: Vec<u64> = if mode == "filter" {
            filter_base.iter().copied().filter(|i| match_hits.contains(i)).collect()
        } else {
            filter_base.clone()
        };
        assert_same(&format!("filter+search mode={mode}"), expected, actual);
    }
}

#[test]
fn time_summary_fast_path_matches_full_scan_and_handles_unordered_missing() {
    let content = LINES.join("\n");
    let source = SourceFile::from_memory("parity.log", content.into_bytes(), None, 1).unwrap();
    let layers = parse_layers(&json!([
        {"id":"t","type":"TIME_RANGE_FILTER","name":"t","enabled":true,"config":{
            "start_time":"2024-01-15 10:01:00","end_time":"2024-01-15 10:04:00",
            "time_format":"auto","exclude_outside_range":true
        }}
    ]))
    .unwrap();
    let summaries = build_chunk_time_summaries(&source, "auto", None).unwrap();
    let mut map = loglayer_core::time_index::TimeSummaryMap::new();
    map.insert("auto".into(), Arc::new(summaries));
    let plain = compute_plan(&source, &layers, None, None).unwrap();
    let summarized = compute_plan_with_summaries_for_test(&source, &layers, &map);
    let expected: Vec<u64> = vec![1, 2, 3, 4];
    assert_same("time full", expected.clone(), bitmap_set(&plain, LINES.len() as u64));
    assert_same("time summary", expected, bitmap_set(&summarized, LINES.len() as u64));
}

fn compute_plan_with_summaries_for_test(
    source: &SourceFile,
    layers: &[loglayer_core::layers::LayerSpec],
    map: &loglayer_core::time_index::TimeSummaryMap,
) -> loglayer_core::plan::PlanResult {
    loglayer_core::plan::compute_plan_with_summaries(source, layers, None, None, Some(map)).unwrap()
}

#[test]
fn encoding_parity_gbk_matches_utf8_plan_and_search() {
    let content = "2026-01-01 INFO 启动\n2026-01-01 ERROR 失败\n2026-01-01 WARN 重试\n";
    let utf8 = SourceFile::from_memory("u.log", content.as_bytes().to_vec(), Some("utf-8"), 1).unwrap();
    let (encoded, _, had_errors) = encoding_rs::GBK.encode(content);
    assert!(!had_errors);
    let gbk = SourceFile::from_memory("g.log", encoded.to_vec(), Some("gbk"), 1).unwrap();
    assert_eq!(utf8.line_count(), gbk.line_count());
    for line in 0..utf8.line_count() {
        assert_same(&format!("encoding line {line}"), utf8.read_physical(line), gbk.read_physical(line));
    }
    let layers = json!([{"id":"f","type":"FILTER","name":"f","enabled":true,"config":{"query":"ERROR"}}]);
    let utf_plan = engine_plan(&utf8, &layers, None);
    let gbk_plan = engine_plan(&gbk, &layers, None);
    assert_same("gbk filter", bitmap_set(&utf_plan, utf8.line_count()), bitmap_set(&gbk_plan, gbk.line_count()));
    let matcher = LineMatcher::compile("ERROR", false, true, false, false).unwrap();
    let utf_match: Vec<u64> = search_lines_bitmap(&utf8, &matcher, 0, None).unwrap().iter().collect();
    let gbk_match: Vec<u64> = search_lines_bitmap(&gbk, &matcher, 0, None).unwrap().iter().collect();
    assert_same("gbk search", utf_match, gbk_match);
}

#[test]
fn rendering_token_parity_for_rules_and_json() {
    let layers_value = json!([
        {"id":"hl","type":"HIGHLIGHT","name":"hl","enabled":true,"config":{"query":"ERROR","color":"#ff0000","opacity":80}},
        {"id":"rt","type":"ROWTINT","name":"rt","enabled":true,"config":{"query":"api","color":"#00ff00","opacity":25}},
        {"id":"jf","type":"JSON_FIELD_HIGHLIGHT","name":"jf","enabled":true,"config":{"field":"level","operator":"equals","value":"ERROR","color":"#123456","opacity":50}}
    ]);
    let layers = parse_render_layers(&layers_value).unwrap();
    let line = render_line_content(1, "ERROR request api failed", &layers, false);
    assert_same(
        "render segments",
        vec![(0usize, 5usize, "highlight|#ff0000|80|0".to_string())],
        line.segments
            .iter()
            .map(|s| (s.start, s.end, s.style_token.clone()))
            .collect(),
    );
    assert_same(
        "render rowtint",
        Some("rowtint|#00ff00|25".to_string()),
        line.row_style.and_then(|s| s.background_token),
    );

    let json_layers = parse_render_layers(&json!([{
        "id":"jf","type":"JSON_FIELD_HIGHLIGHT","name":"jf","enabled":true,
        "config":{"field":"level","operator":"equals","value":"ERROR","color":"#123456","opacity":50}
    }]))
    .unwrap();
    let json_line = render_line_content(7, LINES[7], &json_layers, false);
    assert_same(
        "json field highlight",
        Some("rowtint|#123456|50".to_string()),
        json_line.row_style.and_then(|s| s.background_token),
    );
    let structured = parse_render_layers(&json!([{
        "id":"js","type":"JSON_STRUCTURED","name":"js","enabled":true,"config":{}
    }]))
    .unwrap();
    let rendered = render_line_content(7, LINES[7], &structured, false);
    assert_eq!(rendered.segments.len(), 9);
    assert_eq!(rendered.segments[0].style_token, "highlight|#3b82f6|100|0");
    assert_eq!(rendered.segments[1].style_token, "highlight|#10b981|100|0");
}

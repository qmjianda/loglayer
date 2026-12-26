//! 性能门禁：小 fixture（CI）或 1.3GB dense fixture（nightly/手动 `--full <file>`）。
//! 输出可解析 JSON 并在预算超限时以非 0 退出。

use loglayer_core::cancel::CancelToken;
use loglayer_core::layers::parse_layers;
use loglayer_core::plan::compute_plan_with_summaries;
use loglayer_core::search::{search_lines_bitmap, LineMatcher};
use loglayer_core::source::SourceFile;
use loglayer_core::time_index::{build_chunk_time_summaries, TimeSummaryMap};
use serde_json::json;
use std::io::Write;
use std::sync::Arc;
use std::time::Instant;

#[cfg(target_os = "linux")]
fn rss_anon_mib() -> Option<f64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("RssAnon:") {
            let kb: f64 = rest.split_whitespace().next()?.parse().ok()?;
            return Some(kb / 1024.0);
        }
    }
    None
}

#[cfg(not(target_os = "linux"))]
fn rss_anon_mib() -> Option<f64> {
    None
}

fn generate_small_fixture() -> tempfile::NamedTempFile {
    let file = tempfile::NamedTempFile::new().expect("temp fixture");
    let mut writer = std::io::BufWriter::new(file.reopen().expect("reopen temp"));
    let mut ts_secs = 0u64;
    let mut bytes = 0usize;
    let mut index = 0usize;
    while bytes < 4 * 1024 * 1024 {
        let level = ["INFO", "ERROR", "WARN", "DEBUG"][index % 4];
        let (hour, minute, second) = (
            10 + (ts_secs / 3600) % 12,
            (ts_secs / 60) % 60,
            ts_secs % 60,
        );
        let line = format!(
            "2024-01-15 {hour:02}:{minute:02}:{second:02} {level} request_id={index} service=api payload payload payload\n"
        );
        writer.write_all(line.as_bytes()).expect("write fixture");
        bytes += line.len();
        ts_secs += 1;
        index += 1;
    }
    writer.flush().expect("flush fixture");
    file
}

fn percentile_p99(mut samples: Vec<f64>) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    samples.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    samples[(samples.len() * 99 / 100).min(samples.len() - 1)]
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let full = args.iter().any(|arg| arg == "--full");
    let full_path = args
        .iter()
        .skip(1)
        .find(|arg| !arg.starts_with("--"))
        .cloned();
    let temp_fixture;
    let path = if full {
        let path = full_path
            .or_else(|| std::env::var("LOGLAYER_BENCH_FILE").ok())
            .expect("usage: perf_gate --full <dense-1.3gb-file>");
        std::path::PathBuf::from(path)
    } else {
        temp_fixture = generate_small_fixture();
        temp_fixture.path().to_path_buf()
    };

    let t = Instant::now();
    let source = SourceFile::open(&path, &path, false, None, 1).expect("open source");
    let index_ms = t.elapsed().as_secs_f64() * 1000.0;

    let matcher = LineMatcher::compile("ERROR", false, true, false, false).unwrap();
    let t = Instant::now();
    let matches = search_lines_bitmap(&source, &matcher, 0, None).unwrap();
    let search_ms = t.elapsed().as_secs_f64() * 1000.0;

    let (start, end, start2, end2) = if full {
        (
            "2024-07-01 00:00:00",
            "2024-07-15 00:00:00",
            "2024-07-20 00:00:00",
            "2024-07-25 00:00:00",
        )
    } else {
        (
            "2024-01-15 10:00:00",
            "2024-01-15 10:10:00",
            "2024-01-15 10:02:00",
            "2024-01-15 10:03:00",
        )
    };
    let layers_value = |s: &str, e: &str| {
        json!([{
            "id": "t",
            "type": "TIME_RANGE_FILTER",
            "name": "t",
            "enabled": true,
            "config": {
                "start_time": s, "end_time": e, "time_format": "auto",
                "exclude_outside_range": true
            }
        }])
    };
    let layers = parse_layers(&layers_value(start, end)).unwrap();
    let cancel = CancelToken::new();
    let first_started = Instant::now();
    let summaries = build_chunk_time_summaries(&source, "auto", Some(&cancel)).unwrap();
    let mut summary_map = TimeSummaryMap::new();
    summary_map.insert("auto".into(), Arc::new(summaries));
    let first_plan = compute_plan_with_summaries(
        &source,
        &layers,
        None,
        Some(&cancel),
        Some(&summary_map),
    )
    .unwrap();
    let first_time_ms = first_started.elapsed().as_secs_f64() * 1000.0;

    let layers2 = parse_layers(&layers_value(start2, end2)).unwrap();
    let t = Instant::now();
    let second_plan = compute_plan_with_summaries(
        &source,
        &layers2,
        None,
        Some(&cancel),
        Some(&summary_map),
    )
    .unwrap();
    let second_time_ms = t.elapsed().as_secs_f64() * 1000.0;

    let samples = 200usize;
    let max_start = source.line_count().saturating_sub(100);
    let mut window_samples = Vec::with_capacity(samples);
    for i in 0..samples {
        let start = if max_start == 0 {
            0
        } else {
            ((i as u64).wrapping_mul(7919).wrapping_mul(104729)) % max_start
        };
        let t = Instant::now();
        let window = source.read_physical_window(start, 100);
        assert_eq!(window.len(), 100);
        window_samples.push(t.elapsed().as_secs_f64() * 1000.0);
    }
    let window_p99_ms = percentile_p99(window_samples);
    let rss_anon_mib = rss_anon_mib();

    let budgets = if full {
        json!({
            "indexMs": 500.0, "windowP99Ms": 10.0, "searchMs": 400.0,
            "firstTimeMs": 1500.0, "secondTimeMs": 100.0, "rssAnonMiB": 64.0
        })
    } else {
        json!({
            "indexMs": 500.0, "windowP99Ms": 10.0, "searchMs": 400.0,
            "firstTimeMs": 1500.0, "secondTimeMs": 100.0, "rssAnonMiB": 64.0
        })
    };
    let checks = [
        ("indexMs", index_ms, 500.0),
        ("windowP99Ms", window_p99_ms, 10.0),
        ("searchMs", search_ms, 400.0),
        ("firstTimeMs", first_time_ms, 1500.0),
        ("secondTimeMs", second_time_ms, 100.0),
    ];
    let mut failures = Vec::new();
    for (name, value, budget) in checks {
        if value > budget {
            failures.push(format!("{name}={value:.2} > {budget:.2}"));
        }
    }
    if let Some(rss) = rss_anon_mib {
        if rss > 64.0 {
            failures.push(format!("rssAnonMiB={rss:.2} > 64"));
        }
    }
    let report = json!({
        "fixture": path.to_string_lossy(),
        "full": full,
        "sizeBytes": source.size,
        "lineCount": source.line_count(),
        "indexMs": round2(index_ms),
        "windowP99Ms": round3(window_p99_ms),
        "searchMs": round2(search_ms),
        "searchMatches": matches.count(),
        "firstTimeMs": round2(first_time_ms),
        "firstVisible": first_plan.visible_len,
        "secondTimeMs": round2(second_time_ms),
        "secondVisible": second_plan.visible_len,
        "rssAnonMiB": rss_anon_mib.map(round2),
        "budgets": budgets,
        "pass": failures.is_empty(),
        "failures": failures,
    });
    println!("{}", serde_json::to_string(&report).unwrap());
    if !failures.is_empty() {
        std::process::exit(1);
    }
}

fn round2(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

fn round3(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}

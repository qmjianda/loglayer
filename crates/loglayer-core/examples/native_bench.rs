//! 原生引擎微基准：cargo run --release -p loglayer-core --example native_bench -- <file>

use loglayer_core::cancel::CancelToken;
use loglayer_core::layers::parse_layers;
use loglayer_core::plan::{compute_plan, compute_plan_with_summaries};
use loglayer_core::search::{search_lines_bitmap, LineMatcher};
use loglayer_core::source::SourceFile;
use loglayer_core::time_index::{build_chunk_time_summaries, TimeSummaryMap};
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

#[cfg(target_os = "linux")]
fn rss_anon_kb() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("RssAnon:") {
            return rest.split_whitespace().next()?.parse::<u64>().ok();
        }
    }
    None
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let path = args
        .get(1)
        .cloned()
        .expect("usage: native_bench <file> [start] [end] [start2] [end2]");
    let start = args
        .get(2)
        .cloned()
        .unwrap_or_else(|| "2024-01-15 10:00:00".into());
    let end = args
        .get(3)
        .cloned()
        .unwrap_or_else(|| "2024-01-15 10:10:00".into());
    let start2 = args
        .get(4)
        .cloned()
        .unwrap_or_else(|| "2024-01-15 10:00:20".into());
    let end2 = args
        .get(5)
        .cloned()
        .unwrap_or_else(|| "2024-01-15 10:00:30".into());
    let path = Path::new(&path);
    let t = Instant::now();
    let source = SourceFile::open(path, path, false, None, 1).expect("open source");
    let index_ms = t.elapsed().as_secs_f64() * 1000.0;
    println!(
        "file={:?} size={} lines={} index={:.1}ms",
        path,
        source.size,
        source.line_count(),
        index_ms
    );

    let t = Instant::now();
    let matcher = LineMatcher::compile("ERROR", false, true, false, false).unwrap();
    let matches = search_lines_bitmap(&source, &matcher, 0, None).unwrap();
    println!(
        "search ERROR: {:.1}ms matches={} bytes={}",
        t.elapsed().as_secs_f64() * 1000.0,
        matches.count(),
        matches.byte_size()
    );

    let layers = parse_layers(&serde_json::json!([
        {
            "id": "l1",
            "type": "TIME_RANGE_FILTER",
            "name": "time",
            "enabled": true,
            "config": {
                "start_time": start,
                "end_time": end,
                "time_format": "auto",
                "exclude_outside_range": true
            }
        }
    ]))
    .unwrap();
    let cancel = CancelToken::new();
    let first_started = Instant::now();
    let summaries = build_chunk_time_summaries(&source, "auto", Some(&cancel)).unwrap();
    let summary_ms = first_started.elapsed().as_secs_f64() * 1000.0;
    let mut summary_map = TimeSummaryMap::new();
    summary_map.insert("auto".into(), Arc::new(summaries));
    let scan_started = Instant::now();
    let plan = compute_plan_with_summaries(
        &source,
        &layers,
        None,
        Some(&cancel),
        Some(&summary_map),
    )
    .unwrap();
    let scan_ms = scan_started.elapsed().as_secs_f64() * 1000.0;
    let first_total_ms = first_started.elapsed().as_secs_f64() * 1000.0;
    println!(
        "time filter first: {:.1}ms (summary={:.1}ms scan={:.1}ms) visible={} bytes={}",
        first_total_ms,
        summary_ms,
        scan_ms,
        plan.visible_len,
        plan.byte_size()
    );

    let layers2 = parse_layers(&serde_json::json!([
        {
            "id": "l1",
            "type": "TIME_RANGE_FILTER",
            "name": "time",
            "enabled": true,
            "config": {
                "start_time": start2,
                "end_time": end2,
                "time_format": "auto",
                "exclude_outside_range": true
            }
        }
    ]))
    .unwrap();
    let t = Instant::now();
    let plan2 = compute_plan_with_summaries(
        &source,
        &layers2,
        None,
        Some(&cancel),
        Some(&summary_map),
    )
    .unwrap();
    println!(
        "time filter second range: {:.1}ms visible={}",
        t.elapsed().as_secs_f64() * 1000.0,
        plan2.visible_len
    );

    let _ = compute_plan(&source, &layers, None, Some(&cancel)).unwrap();
    let sample_count = 200usize;
    let max_start = source.line_count().saturating_sub(100);
    let mut window_times = Vec::with_capacity(sample_count);
    for i in 0..sample_count {
        let start = if max_start == 0 {
            0
        } else {
            ((i as u64).wrapping_mul(7919).wrapping_mul(104729)) % max_start
        };
        let t = Instant::now();
        let window = source.read_physical_window(start, 100);
        assert_eq!(window.len(), 100);
        window_times.push(t.elapsed().as_secs_f64() * 1000.0);
    }
    window_times.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let p99 = window_times[(sample_count * 99 / 100).min(sample_count - 1)];
    println!("random 100-line window p99: {:.3}ms", p99);
    #[cfg(target_os = "linux")]
    if let Some(kb) = rss_anon_kb() {
        println!("RssAnon: {} KiB (excluding mmap file pages)", kb);
    }
}

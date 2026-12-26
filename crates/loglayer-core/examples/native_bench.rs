//! 原生引擎微基准：cargo run --release -p loglayer-core --example native_bench -- <file>

use loglayer_core::cancel::CancelToken;
use loglayer_core::layers::parse_layers;
use loglayer_core::plan::compute_plan;
use loglayer_core::search::{search_lines_bitmap, LineMatcher};
use loglayer_core::source::SourceFile;
use std::path::Path;
use std::time::Instant;

fn main() {
    let path = std::env::args().nth(1).expect("usage: native_bench <file>");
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

    let layers_json = serde_json::json!([
        {
            "id": "l1",
            "type": "TIME_RANGE_FILTER",
            "name": "time",
            "enabled": true,
            "config": {
                "start_time": "2024-01-15 10:00:00",
                "end_time": "2024-01-15 10:10:00",
                "time_format": "auto",
                "exclude_outside_range": true
            }
        }
    ]);
    let layers = parse_layers(&layers_json).unwrap();
    let t = Instant::now();
    let plan = compute_plan(&source, &layers, None, Some(&CancelToken::new())).unwrap();
    println!(
        "time filter: {:.1}ms visible={} bytes={}",
        t.elapsed().as_secs_f64() * 1000.0,
        plan.visible_len,
        plan.byte_size()
    );
}

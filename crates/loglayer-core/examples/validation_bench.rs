//! 打开前严格校验与索引基准：cargo run --release -p loglayer-core --example validation_bench -- <file>

use loglayer_core::source::SourceFile;
use loglayer_core::text_validation::validate_log_file;
use std::path::Path;
use std::time::Instant;

fn ms(elapsed: std::time::Duration) -> f64 {
    elapsed.as_secs_f64() * 1000.0
}

fn main() {
    let path_arg = std::env::args()
        .nth(1)
        .expect("usage: validation_bench <file>");
    let path = Path::new(&path_arg);

    let start = Instant::now();
    let source = SourceFile::open(path, path, false, None, 1).expect("open source");
    println!(
        "index: {:.1}ms lines={} bytes={}",
        ms(start.elapsed()),
        source.line_count(),
        source.size
    );

    for round in 0..2 {
        let start = Instant::now();
        let inspection = validate_log_file(path, None).expect("validate");
        println!(
            "validate#{round}: {:.1}ms status={} encoding={} invalid={} nul={}",
            ms(start.elapsed()),
            inspection.status,
            inspection.encoding,
            inspection.invalid_bytes,
            inspection.nul_count
        );
    }

    let start = Instant::now();
    let inspection = validate_log_file(path, None).expect("validate");
    let source = SourceFile::open(path, path, false, None, 2).expect("open source");
    println!(
        "validate+index: {:.1}ms status={} lines={}",
        ms(start.elapsed()),
        inspection.status,
        source.line_count()
    );
}

//! 大文件严格校验/检查/转换的峰值内存回归。
//!
//! 规格：`openspec/specs/invalid-log-file-conversion/spec.md`
//! 「后端 MUST 从未修改的源文件流式读取…转换 MUST 有界内存执行」「转换过程内存占用不随文件大小线性增长」。
//! 打开/切换编码的完整严格校验与 `inspect_text_file` 同样不得把整文件读入内存。

use loglayer_core::text_validation::{
    convert_log_file_snapshot, inspect_log_file, validate_log_file, DEFAULT_POLICY_ID,
};
use std::alloc::{GlobalAlloc, Layout, System};
use std::fs::File;
use std::io::{BufWriter, Write};
use std::sync::atomic::{AtomicUsize, Ordering};

struct CountingAllocator;

static CURRENT: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if !ptr.is_null() {
            let current = CURRENT.fetch_add(layout.size(), Ordering::SeqCst) + layout.size();
            PEAK.fetch_max(current, Ordering::SeqCst);
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        CURRENT.fetch_sub(layout.size(), Ordering::SeqCst);
        System.dealloc(ptr, layout);
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let new_ptr = System.realloc(ptr, layout, new_size);
        if !new_ptr.is_null() {
            CURRENT.fetch_sub(layout.size(), Ordering::SeqCst);
            let current = CURRENT.fetch_add(new_size, Ordering::SeqCst) + new_size;
            PEAK.fetch_max(current, Ordering::SeqCst);
        }
        new_ptr
    }
}

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

/// 统计单次操作期间相对基线新增的峰值堆分配字节数。
fn measure_peak<T>(operation: impl FnOnce() -> T) -> (T, usize) {
    let baseline = CURRENT.load(Ordering::SeqCst);
    PEAK.store(baseline, Ordering::SeqCst);
    let outcome = operation();
    let peak = PEAK.load(Ordering::SeqCst).saturating_sub(baseline);
    (outcome, peak)
}

fn write_large_file(path: &std::path::Path, bytes: usize, with_invalid: bool) {
    const LINE: &[u8] = b"2026-12-26 10:00:00 INFO normal line payload 0123456789abcdef\n";
    const BAD_LINE: &[u8] = b"2026-12-26 10:00:01 ERROR bad \x81\x00 byte\n";
    let file = File::create(path).unwrap();
    let mut writer = BufWriter::with_capacity(64 * 1024, file);
    let mut written = 0usize;
    while written < bytes {
        writer.write_all(LINE).unwrap();
        written += LINE.len();
        if with_invalid && written % (256 * 1024) < LINE.len() + BAD_LINE.len() {
            writer.write_all(BAD_LINE).unwrap();
            written += BAD_LINE.len();
        }
    }
    writer.flush().unwrap();
}

#[test]
fn large_file_validation_inspection_and_conversion_memory_is_bounded() {
    const FILE_BYTES: usize = 32 * 1024 * 1024;
    // 当前实现整文件读入内存时峰值 ≥ FILE_BYTES；流式实现应远低于该阈值。
    const MAX_PEAK_BYTES: usize = 12 * 1024 * 1024;

    let dir = tempfile::tempdir().unwrap();

    // 1) 合法大文件打开前严格校验（每次 open_file / set_file_encoding 都会走这里）
    let valid_path = dir.path().join("valid-large.log");
    write_large_file(&valid_path, FILE_BYTES, false);
    let (valid_result, valid_peak) = measure_peak(|| validate_log_file(&valid_path, None).unwrap());
    assert_eq!(valid_result.status, "valid");
    assert!(
        valid_peak < MAX_PEAK_BYTES,
        "validate_log_file peak heap {valid_peak} bytes exceeds {MAX_PEAK_BYTES} (file {FILE_BYTES})"
    );

    // 2) 非法大文件检查（带快照哈希）+ 流式转换
    let invalid_path = dir.path().join("invalid-large.log");
    write_large_file(&invalid_path, FILE_BYTES, true);
    let (inspection, inspect_peak) =
        measure_peak(|| inspect_log_file(&invalid_path, Some("utf-8"), None).unwrap());
    assert_eq!(inspection.status, "invalid_text");
    assert!(inspection.invalid_bytes > 0);
    assert!(inspection.nul_count > 0);
    let snapshot = inspection.snapshot.clone().expect("inspection must carry snapshot");
    assert_eq!(snapshot.sha256.len(), 64);
    assert!(
        inspect_peak < MAX_PEAK_BYTES,
        "inspect_log_file peak heap {inspect_peak} bytes exceeds {MAX_PEAK_BYTES} (file {FILE_BYTES})"
    );

    let outdir = dir.path().join("converted");
    let (record, convert_peak) = measure_peak(|| {
        convert_log_file_snapshot(
            &invalid_path,
            &snapshot,
            Some("utf-8"),
            DEFAULT_POLICY_ID,
            &outdir,
            None,
        )
        .unwrap()
    });
    assert!(record.output_bytes > 0);
    assert_eq!(
        std::fs::metadata(&record.output_path).unwrap().len(),
        record.output_bytes
    );
    assert!(
        convert_peak < MAX_PEAK_BYTES,
        "convert_log_file_snapshot peak heap {convert_peak} bytes exceeds {MAX_PEAK_BYTES} (file {FILE_BYTES})"
    );
    println!(
        "memory peaks: validate={valid_peak} inspect={inspect_peak} convert={convert_peak} (budget {MAX_PEAK_BYTES}, file {FILE_BYTES})"
    );
}

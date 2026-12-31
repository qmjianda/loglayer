//! 编码归一化/裁剪/解码热路径的确定性分配计数回归。
//!
//! 规格：`openspec/changes/optimize-encoding-normalization-hotpath/specs/encoding-normalization-hotpath/spec.md`
//! 「热路径消除每行编码归一化分配且性能达标」。
//! 独立 integration test binary 仅含单个 `#[test]`，顺序执行且不 spawn 线程，
//! 用计数 `GlobalAlloc` 断言结果，不依赖 timing / 不污染 lib 并行单测。

use loglayer_core::encoding;
use loglayer_core::SourceFile;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicUsize, Ordering};

struct CountingAllocator;

static ALLOCS: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = System.alloc(layout);
        if !ptr.is_null() {
            ALLOCS.fetch_add(1, Ordering::SeqCst);
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout);
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let new_ptr = System.realloc(ptr, layout, new_size);
        if !new_ptr.is_null() {
            ALLOCS.fetch_add(1, Ordering::SeqCst);
        }
        new_ptr
    }
}

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

fn allocation_count(operation: impl FnOnce()) -> usize {
    let before = ALLOCS.load(Ordering::SeqCst);
    operation();
    ALLOCS.load(Ordering::SeqCst).saturating_sub(before)
}

#[test]
fn encoding_hotpath_allocations_are_zero_for_canonical_and_ascii_aliases() {
    let canonical_ids = [
        "utf-8",
        "utf-16-le",
        "utf-16-be",
        "gbk",
        "gb18030",
        "big5",
        "shift_jis",
        "euc-jp",
        "euc-kr",
        "windows-1252",
        "windows-1251",
    ];
    let aliases = [
        "UTF-8",
        "utf_8",
        "utf-8-sig",
        "ASCII",
        "us-ascii",
        "UTF-16 LE",
        "utf16",
        "UTF_16_BE",
        "GBK",
        "gb2312",
        "GB_2312",
        "cp936",
        "x-gbk",
        "gb18030",
        "Big5",
        "big5-hkscs",
        "cp950",
        "Shift_JIS",
        "Shift-JIS",
        "sjis",
        "cp932",
        "windows-31j",
        "EUC_JP",
        "xeucjp",
        "euc-kr",
        "cp949",
        "windows-949",
        "ksc5601",
        "windows-1252",
        "latin1",
        "ISO_8859_1",
        "windows-1251",
        "cp1251",
        "u t f - 8",
        "\tUTF-8\n",
        "\u{a0}utf-8\u{a0}",
        "u--t__f  8",
    ];

    // normalize_encoding / trim_line_cr：canonical 与全部 ASCII 别名零分配。
    let allocs = allocation_count(|| {
        for _ in 0..100 {
            for input in canonical_ids.iter().chain(aliases.iter()) {
                let normalized = encoding::normalize_encoding(black_box(*input));
                black_box(normalized);
                let trimmed = encoding::trim_line_cr(b"line content\r", black_box(*input));
                black_box(trimmed.len());
            }
        }
    });
    assert_eq!(
        allocs, 0,
        "normalize_encoding/trim_line_cr should not allocate for canonical or ASCII alias inputs"
    );

    // 有效 UTF-8 解码保持 Cow::Borrowed 且零分配（含 alias 输入）。
    let utf8_alloc = allocation_count(|| {
        for _ in 0..100 {
            for input in ["utf-8", "UTF-8", "utf_8", "utf-8-sig"].iter() {
                let cow = encoding::decode_cow(b"valid utf-8 line", black_box(*input));
                assert!(matches!(cow, std::borrow::Cow::Borrowed(_)));
                black_box(cow.len());
            }
        }
    });
    assert_eq!(utf8_alloc, 0, "valid UTF-8 decode_cow must stay borrowed and alloc-free");

    // 非 UTF-8 编码：仅解码结果 String 自有的 1 次分配/调用。
    let gbk_bytes = b"2026-12-31 INFO \xc4\xe3\xba\xc3";
    for input in ["gbk", "GBK", "gb2312", "cp936"] {
        let allocs = allocation_count(|| {
            for _ in 0..100 {
                let cow = encoding::decode_cow(gbk_bytes, black_box(input));
                black_box(cow.len());
            }
        });
        assert_eq!(allocs, 100, "gbk decode should allocate only the decoded String ({input})");
    }
    let utf16le = b"2\0 0\0 2\0 6\0 I\0 N\0 F\0 O\0";
    for input in ["utf-16-le", "UTF-16 LE", "utf16", "utf16le"] {
        let allocs = allocation_count(|| {
            for _ in 0..100 {
                let cow = encoding::decode_cow(utf16le, black_box(input));
                black_box(cow.len());
            }
        });
        assert_eq!(
            allocs, 100,
            "utf-16-le decode should allocate only the decoded String ({input})"
        );
    }
    let utf16be = b"\0A\0B\0C";
    for input in ["utf-16-be", "UTF-16 BE", "utf16be"] {
        let allocs = allocation_count(|| {
            for _ in 0..100 {
                let cow = encoding::decode_cow(utf16be, black_box(input));
                black_box(cow.len());
            }
        });
        assert_eq!(
            allocs, 100,
            "utf-16-be decode should allocate only the decoded String ({input})"
        );
    }

    // 非 ASCII 输入语义保持（回退路径允许分配）。
    assert_eq!(encoding::normalize_encoding("üTf-8"), None);
    assert_eq!(encoding::normalize_encoding("ut\u{a0}f8"), None);
    assert_eq!(encoding::normalize_encoding("\u{a0}utf-8"), Some("utf-8"));
    assert_eq!(encoding::normalize_encoding("UTF-8\u{0301}"), None);
    assert_eq!(
        encoding::decode_cow(b"bad \xff end", "utf-8"),
        "bad \u{fffd} end"
    );

    // SourceFile 逐行解码（UTF-8，CRLF）：每行零分配（修复前为 4 次/行）。
    let mut content = Vec::new();
    for i in 0..2000 {
        content.extend_from_slice(format!("2026-12-31 INFO line {i} payload\r\n").as_bytes());
    }
    let source = SourceFile::from_memory("alloc.log", content, Some("utf-8"), 1).unwrap();
    let mut seen = 0usize;
    let allocs = allocation_count(|| {
        for (_, line) in source.raw_lines() {
            let cow = source.decode_cow(line);
            assert!(matches!(cow, std::borrow::Cow::Borrowed(_)));
            seen += 1;
            black_box(cow.len());
        }
    });
    assert_eq!(seen, 2000);
    assert_eq!(
        allocs, 0,
        "SourceFile::decode_cow should be allocation-free per UTF-8 line (baseline was 4 allocs/line)"
    );
}

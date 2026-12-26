//! 行级匹配器与搜索执行：文本/正则/大小写/全词 + 编码感知。

use crate::bitmap::LineBitmap;
use crate::cancel::{CancelToken, ProgressCallback};
use crate::source::{CoreError, SourceFile};
use regex::bytes::Regex as BytesRegex;
use rayon::prelude::*;
use regex::{Regex, RegexBuilder};

#[derive(Debug, Clone)]
pub struct LineMatcher {
    pub query: String,
    pub regex: bool,
    pub case_sensitive: bool,
    pub whole_word: bool,
    pub invert: bool,
    text: Regex,
    bytes: Option<BytesRegex>,
}

impl LineMatcher {
    pub fn compile(
        query: &str,
        regex: bool,
        case_sensitive: bool,
        whole_word: bool,
        invert: bool,
    ) -> Result<Self, CoreError> {
        let base = if regex {
            query.to_string()
        } else {
            regex::escape(query)
        };
        let pattern = format!("(?:{base})");
        let text = RegexBuilder::new(&pattern)
            .case_insensitive(!case_sensitive)
            .build()
            .map_err(|e| CoreError::InvalidPattern(e.to_string()))?;
        let bytes_compiled = if pattern.is_ascii() {
            regex::bytes::RegexBuilder::new(&pattern)
                .case_insensitive(!case_sensitive)
                .build()
                .ok()
        } else {
            None
        };
        Ok(Self {
            query: query.to_string(),
            regex,
            case_sensitive,
            whole_word,
            invert,
            text,
            bytes: bytes_compiled,
        })
    }

    pub fn matches_text(&self, text: &str) -> bool {
        let matched = if self.whole_word {
            self.text.find_iter(text).any(|m| {
                let before = text[..m.start()].chars().next_back();
                let after = text[m.end()..].chars().next();
                !before.map(is_word_char).unwrap_or(false)
                    && !after.map(is_word_char).unwrap_or(false)
            })
        } else {
            self.text.is_match(text)
        };
        if self.invert { !matched } else { matched }
    }

    pub fn matches_bytes(&self, bytes: &[u8], ascii_compatible: bool) -> bool {
        let matched = if ascii_compatible {
            if let Some(re) = &self.bytes {
                if self.whole_word {
                    re.find_iter(bytes).any(|m| {
                        let before = m.start().checked_sub(1).map(|i| bytes[i]);
                        let after = bytes.get(m.end()).copied();
                        !before.map(is_word_byte).unwrap_or(false)
                            && !after.map(is_word_byte).unwrap_or(false)
                    })
                } else {
                    re.is_match(bytes)
                }
            } else {
                self.matches_text(&String::from_utf8_lossy(bytes))
            }
        } else {
            self.matches_text(&String::from_utf8_lossy(bytes))
        };
        if self.invert { !matched } else { matched }
    }
}

pub fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

pub fn is_word_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b >= 0x80
}

/// 在源文件上按行匹配，返回位图结果；`from_line` 允许只扫描追加后缀。
pub fn search_lines_bitmap(
    source: &SourceFile,
    matcher: &LineMatcher,
    from_line: u64,
    cancel: Option<&CancelToken>,
) -> Result<LineBitmap, CoreError> {
    search_lines_bitmap_with_progress(source, matcher, from_line, cancel, None)
}

pub fn search_lines_bitmap_with_progress(
    source: &SourceFile,
    matcher: &LineMatcher,
    from_line: u64,
    cancel: Option<&CancelToken>,
    progress: Option<ProgressCallback<'_>>,
) -> Result<LineBitmap, CoreError> {
    let universe = source.line_count();
    if matcher.query.is_empty() && !matcher.invert {
        return Ok(LineBitmap::empty(universe));
    }
    if let Some(token) = cancel {
        token.check()?;
    }
    let ascii_compatible = source.index.line_break.len() == 1;
    let lb = source.index.line_break;
    // 常见快速路径：ASCII 单字节换行 + 字面量搜索（非反转/非正则/不含换行）。
    // 在整块字节上做一次 regex find_iter，再按换行位置映射回行号，避免逐行正则调用开销。
    let fast_literal = ascii_compatible
        && lb == b"\n"
        && matcher.bytes.is_some()
        && !matcher.regex
        && !matcher.invert
        && !matcher.query.as_bytes().contains(&b'\n');
    let ranges = source.chunk_ranges_from(from_line);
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
            if fast_literal {
                let re = matcher.bytes.as_ref().unwrap();
                let bytes = range.bytes;
                let mut line = range.line_start;
                let mut scan_pos = 0usize;
                let mut match_index = 0usize;
                for found in re.find_iter(bytes) {
                    if let Some(token) = cancel {
                        if match_index % 4096 == 0 {
                            token.check()?;
                        }
                    }
                    match_index += 1;
                    let start = found.start();
                    if start > scan_pos {
                        line += memchr::memchr_iter(b'\n', &bytes[scan_pos..start]).count() as u64;
                        scan_pos = start;
                    }
                    if matcher.whole_word {
                        let before = start.checked_sub(1).map(|i| bytes[i]);
                        let after = bytes.get(found.end()).copied();
                        if before.map(is_word_byte).unwrap_or(false)
                            || after.map(is_word_byte).unwrap_or(false)
                        {
                            continue;
                        }
                    }
                    if line >= from_line && line < range.line_end {
                        let local = (line - range.line_start) as usize;
                        if local < chunk_lines as usize {
                            words[local / 64] |= 1u64 << (local % 64);
                        }
                    }
                }
                let done = completed.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
                if let Some(callback) = progress {
                    callback((done as f32 / total_chunks).min(1.0));
                }
                return Ok((range.line_start, words));
            }
            let mut counter = 0usize;
            for (idx, line_bytes) in SourceFile::chunk_iter(range.bytes, range.line_start, lb) {
                if let Some(token) = cancel {
                    if counter % 4096 == 0 && idx >= from_line {
                        token.check()?;
                    }
                }
                counter += 1;
                if idx < from_line {
                    continue;
                }
                let matched = if matcher.bytes.is_some() && ascii_compatible {
                    matcher.matches_bytes(line_bytes, true)
                } else {
                    let cow = source.decode_cow(line_bytes);
                    matcher.matches_text(&cow)
                };
                if matched {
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
    Ok(LineBitmap::from_chunk_bits(universe, chunks))
}

/// 兼容辅助：一次性返回升序物理行号（内部仍走块并行位图）。
pub fn search_lines(
    source: &SourceFile,
    matcher: &LineMatcher,
) -> Result<Vec<u64>, CoreError> {
    Ok(search_lines_bitmap(source, matcher, 0, None)?.to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn literal_case_and_whole_word() {
        let m = LineMatcher::compile("error", false, false, false, false).unwrap();
        assert!(m.matches_text("ERROR happened"));
        assert!(!m.matches_text("nothing"));
        let w = LineMatcher::compile("ERROR", false, true, true, false).unwrap();
        assert!(w.matches_text("a ERROR b"));
        assert!(!w.matches_text("ERROR_CODE"));
        assert!(!w.matches_text("MYERROR"));
        let inv = LineMatcher::compile("error", false, false, false, true).unwrap();
        assert!(inv.matches_text("ok"));
        assert!(!inv.matches_text("ERROR"));
    }

    #[test]
    fn invalid_regex_returns_error() {
        assert!(LineMatcher::compile("(", true, false, false, false).is_err());
    }

    #[test]
    fn fast_literal_path_matches_reference_scan() {
        let content = "ERROR first\r\nno match\nmyERROR tail\nERROR whole ERROR\n\nerror lower case\nlast ERROR";
        let mut f = tempfile::NamedTempFile::new().unwrap();
        use std::io::Write;
        f.write_all(content.as_bytes()).unwrap();
        f.flush().unwrap();
        let source = SourceFile::open(f.path(), f.path(), false, None, 1).unwrap();

        fn reference(source: &SourceFile, matcher: &LineMatcher, from_line: u64) -> Vec<u64> {
            let mut out = Vec::new();
            for (idx, line) in source.raw_lines() {
                if idx < from_line {
                    continue;
                }
                if matcher.query.is_empty() && !matcher.invert {
                    continue;
                }
                let matched = matcher.matches_bytes(line, true);
                if matched {
                    out.push(idx);
                }
            }
            out
        }

        for (query, regex, case_sensitive, whole_word, invert) in [
            ("ERROR", false, true, false, false),
            ("error", false, false, false, false),
            ("ERROR", false, false, true, false),
            ("ERROR", false, true, true, false),
            ("ERROR", false, false, true, true),
            ("ERR.*", true, true, false, false),
            ("错误", false, false, false, false),
        ] {
            let matcher =
                LineMatcher::compile(query, regex, case_sensitive, whole_word, invert).unwrap();
            let full = search_lines_bitmap(&source, &matcher, 0, None).unwrap().to_vec();
            assert_eq!(full, reference(&source, &matcher, 0), "query={query}");
            let partial = search_lines_bitmap(&source, &matcher, 3, None).unwrap().to_vec();
            assert_eq!(
                partial,
                reference(&source, &matcher, 3),
                "partial query={query}"
            );
        }
    }

    #[test]
    fn progress_callback_and_mid_scan_cancellation() {
        let mut content = String::new();
        for i in 0..30000 {
            content.push_str(&format!("2024-01-15 10:00:00 INFO needle line {i} payload payload\n"));
        }
        let mut f = tempfile::NamedTempFile::new().unwrap();
        use std::io::Write;
        f.write_all(content.as_bytes()).unwrap();
        f.flush().unwrap();
        let source = SourceFile::open(f.path(), f.path(), false, None, 1).unwrap();
        assert!(source.line_count() > 20000);
        let matcher = LineMatcher::compile("needle", false, false, false, false).unwrap();
        let max_seen = std::sync::Mutex::new(0.0f32);
        let count = std::sync::atomic::AtomicUsize::new(0);
        let bitmap = search_lines_bitmap_with_progress(
            &source,
            &matcher,
            0,
            None,
            Some(&|p| {
                let mut max = max_seen.lock().unwrap();
                if p > *max {
                    *max = p;
                }
                count.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            }),
        )
        .unwrap();
        assert_eq!(bitmap.count(), source.line_count());
        assert!(count.load(std::sync::atomic::Ordering::Relaxed) >= 2);
        assert!((*max_seen.lock().unwrap() - 1.0).abs() < 1e-6);

        // 扫描过程中由进度回调触发取消：必须返回 Cancelled 且不产出部分结果
        let token = CancelToken::new();
        let token_in_callback = token.clone();
        let result = search_lines_bitmap_with_progress(
            &source,
            &matcher,
            0,
            Some(&token),
            Some(&|p| {
                if p > 0.0 {
                    token_in_callback.cancel();
                }
            }),
        );
        assert!(matches!(result, Err(CoreError::Cancelled)));
    }

    #[test]
    fn unix_query_unicode() {
        let m = LineMatcher::compile("错误", false, false, false, false).unwrap();
        assert!(m.matches_text("发生错误了"));
        assert!(m.matches_bytes("发生错误了".as_bytes(), true));
    }
}

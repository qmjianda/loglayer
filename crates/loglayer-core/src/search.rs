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
    /// 整词 + 正则模式：将边界条件编入整体正则，确保替代分支可在边界检查失败时回退。
    whole_regex: Option<Regex>,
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
        let whole_regex = if whole_word && regex {
            compile_whole_word_wrapper(query, !case_sensitive)
        } else {
            None
        };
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
            whole_regex,
            bytes: bytes_compiled,
        })
    }

    pub fn matches_text(&self, text: &str) -> bool {
        // 与显示/导出/行字节路径一致：CRLF 的行尾 CR 不是行内容。
        let text = text.strip_suffix('\r').unwrap_or(text);
        let matched = if let Some(wrapper) = &self.whole_regex {
            wrapper.is_match(text)
        } else if self.whole_word {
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
        self.matches_bytes_with_encoding(bytes, ascii_compatible, "utf-8")
    }

    /// 按源编码匹配单行字节：多字节/单字节编码与非 UTF-8 整词边界解码后按文本语义匹配，
    /// 仅在 UTF-8 或纯 ASCII 行等可安全按字节搜索的场景走字节正则快路径。
    pub fn matches_bytes_with_encoding(
        &self,
        bytes: &[u8],
        ascii_compatible: bool,
        encoding: &str,
    ) -> bool {
        let bytes = crate::encoding::trim_line_cr(bytes, encoding);
        if self.whole_regex.is_some() {
            let text = crate::encoding::decode_cow(bytes, encoding);
            return self.matches_text(&text);
        }
        let Some(re) = &self.bytes else {
            let text = crate::encoding::decode_cow(bytes, encoding);
            return self.matches_text(&text);
        };
        let ascii_only = bytes.is_ascii();
        let can_search_bytes = ascii_compatible
            && match encoding {
                "utf-8" => true,
                "windows-1252" | "windows-1251" => ascii_only || !self.whole_word,
                _ => ascii_only,
            };
        if !can_search_bytes {
            let text = crate::encoding::decode_cow(bytes, encoding);
            return self.matches_text(&text);
        }
        let matched = if self.whole_word {
            re.find_iter(bytes).any(|m| {
                !utf8_word_before(bytes, m.start()) && !utf8_word_after(bytes, m.end())
            })
        } else {
            re.is_match(bytes)
        };
        if self.invert { !matched } else { matched }
    }
}

fn ascii_byte_search_safe(encoding: &str) -> bool {
    matches!(encoding, "utf-8" | "windows-1252" | "windows-1251")
}

/// 取 `pos` 之前的 UTF-8 字符并判断是否为词字符（无效字节保守视为词字符）。
fn utf8_word_before(bytes: &[u8], pos: usize) -> bool {
    if pos == 0 {
        return false;
    }
    let mut start = pos - 1;
    while start > 0 && (bytes[start] & 0xC0) == 0x80 && pos - start < 4 {
        start -= 1;
    }
    match std::str::from_utf8(&bytes[start..pos]) {
        Ok(text) => text.chars().next_back().map(is_word_char).unwrap_or(false),
        Err(_) => true,
    }
}

/// 取 `pos` 处的 UTF-8 字符并判断是否为词字符（无效字节保守视为词字符）。
fn utf8_word_after(bytes: &[u8], pos: usize) -> bool {
    if pos >= bytes.len() {
        return false;
    }
    let lead = bytes[pos];
    let width = if lead < 0x80 {
        1
    } else if lead >> 5 == 0b110 {
        2
    } else if lead >> 4 == 0b1110 {
        3
    } else if lead >> 3 == 0b11110 {
        4
    } else {
        return true;
    };
    match bytes
        .get(pos..pos + width)
        .and_then(|slice| std::str::from_utf8(slice).ok())
    {
        Some(text) => text.chars().next().map(is_word_char).unwrap_or(false),
        None => true,
    }
}

const WHOLE_WORD_CLASS: &str = r"\p{Alphabetic}\p{N}_";

/// 构造“前后均为非词字符或行首尾”的整体正则；捕获组 1 为原匹配跨度。
pub fn whole_word_regex_pattern(base: &str) -> String {
    format!(r"(?:\A|[^{WHOLE_WORD_CLASS}])({base})(?:\z|[^{WHOLE_WORD_CLASS}])")
}

/// 编译整词整体正则：替代分支（如 `foo|foobar`）可在边界不满足时由正则引擎回退到更长分支。
pub fn compile_whole_word_wrapper(base: &str, case_insensitive: bool) -> Option<Regex> {
    RegexBuilder::new(&whole_word_regex_pattern(base))
        .case_insensitive(case_insensitive)
        .build()
        .ok()
}

pub fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// 整词边界的统一语义：匹配区间前后字符均不得为 Unicode 词字符；
/// 不依赖 `\b`（其在匹配首尾为非词字符时与“前后非词”语义不同）。
pub fn word_boundary_ok(content: &str, start: usize, end: usize) -> bool {
    let before = content[..start]
        .chars()
        .next_back()
        .map(is_word_char)
        .unwrap_or(false);
    let after = content[end..]
        .chars()
        .next()
        .map(is_word_char)
        .unwrap_or(false);
    !before && !after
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
        && !matcher.query.as_bytes().contains(&b'\n')
        && !matcher.query.as_bytes().contains(&b'\r')
        && ascii_byte_search_safe(&source.encoding)
        && (!matcher.whole_word || source.encoding == "utf-8");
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
                    if matcher.whole_word
                        && (utf8_word_before(bytes, start)
                            || utf8_word_after(bytes, found.end()))
                    {
                        continue;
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
                let content_bytes = source.line_content_bytes(line_bytes);
                let matched = if matcher.bytes.is_some() && ascii_compatible {
                    matcher.matches_bytes_with_encoding(content_bytes, true, &source.encoding)
                } else {
                    let cow = source.decode_cow(content_bytes);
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
    fn whole_word_regex_alternation_matches_longer_branch_with_boundaries() {
        let matcher = LineMatcher::compile("foo|foobar", true, true, true, false).unwrap();
        assert!(matcher.matches_text("foobar"));
        assert!(matcher.matches_text("foo"));
        assert!(!matcher.matches_text("foobarbaz"));
        let cjk = LineMatcher::compile("错误|错误码", true, true, true, false).unwrap();
        assert!(cjk.matches_text("错误码"));
        assert!(!cjk.matches_text("错误码表"));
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

    #[test]
    fn crlf_line_endings_do_not_leak_cr_into_search_matching() {
        use std::io::Write as _;
        let mut f = tempfile::NamedTempFile::new().unwrap();
        f.write_all(b"ERROR alpha\r\nINFO beta\r\nERROR gamma\r\n").unwrap();
        f.flush().unwrap();
        let source = SourceFile::open(f.path(), f.path(), false, None, 1).unwrap();

        let anchored = LineMatcher::compile("ERROR alpha$", true, true, false, false).unwrap();
        assert_eq!(
            search_lines(&source, &anchored).unwrap(),
            vec![0],
            "CRLF 行尾 \\r 不得阻止正则 $ 锚定匹配"
        );
        let cr_regex = LineMatcher::compile("\\r", true, true, false, false).unwrap();
        assert_eq!(
            search_lines(&source, &cr_regex).unwrap(),
            Vec::<u64>::new(),
            "行内容语义不包含行尾 \\r"
        );
        let cr_literal = LineMatcher::compile("\r", false, true, false, false).unwrap();
        assert_eq!(search_lines(&source, &cr_literal).unwrap(), Vec::<u64>::new());

        let utf16: Vec<u8> = "ERROR alpha\r\nINFO beta\r\n"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        let mut u = tempfile::NamedTempFile::new().unwrap();
        u.write_all(&utf16).unwrap();
        u.flush().unwrap();
        let u_source =
            SourceFile::open(u.path(), u.path(), false, Some("utf-16-le"), 2).unwrap();
        let u_anchored = LineMatcher::compile("ERROR alpha$", true, true, false, false).unwrap();
        assert_eq!(
            search_lines(&u_source, &u_anchored).unwrap(),
            vec![0],
            "UTF-16LE CRLF 行尾 CR 码元同样必须移除"
        );
    }

    #[test]
    fn search_preserves_line_leading_bom_bytes_and_text_consistently() {
        use std::io::Write as _;
        let mut f = tempfile::NamedTempFile::new().unwrap();
        f.write_all(b"first\n\xef\xbb\xbfERROR beta\n").unwrap();
        f.flush().unwrap();
        let source = SourceFile::open(f.path(), f.path(), false, None, 1).unwrap();
        let literal = LineMatcher::compile("\u{feff}ERROR", false, true, false, false).unwrap();
        assert_eq!(search_lines(&source, &literal).unwrap(), vec![1]);
        for (idx, bytes) in source.raw_lines() {
            assert_eq!(
                literal.matches_bytes(bytes, true),
                literal.matches_text(&source.decode_cow(bytes)),
                "line {idx} 字节快路径与解码文本匹配必须一致"
            );
        }

        let mut utf16 = Vec::new();
        for unit in "first\n\u{feff}ERROR beta\n".encode_utf16() {
            utf16.extend_from_slice(&unit.to_le_bytes());
        }
        let mut u = tempfile::NamedTempFile::new().unwrap();
        u.write_all(&utf16).unwrap();
        u.flush().unwrap();
        let u_source =
            SourceFile::open(u.path(), u.path(), false, Some("utf-16-le"), 2).unwrap();
        let u_literal = LineMatcher::compile("\u{feff}ERROR", false, true, false, false).unwrap();
        assert_eq!(search_lines(&u_source, &u_literal).unwrap(), vec![1]);
        assert_eq!(
            u_source.read_physical(1).as_deref(),
            Some("\u{feff}ERROR beta")
        );
    }

    #[test]
    fn whole_word_uses_unicode_boundaries_and_encoding_aware_decode() {
        use std::io::Write as _;
        let mut f = tempfile::NamedTempFile::new().unwrap();
        f.write_all("发生ERROR报错\n，ERROR！\nERROR_CODE\nERROR plain\n".as_bytes())
            .unwrap();
        f.flush().unwrap();
        let source = SourceFile::open(f.path(), f.path(), false, None, 1).unwrap();
        let matcher = LineMatcher::compile("ERROR", false, true, true, false).unwrap();
        assert_eq!(
            search_lines(&source, &matcher).unwrap(),
            vec![1, 3],
            "整词只应命中标点/空白边界行"
        );
        for (idx, bytes) in source.raw_lines() {
            assert_eq!(
                matcher.matches_bytes(bytes, true),
                matcher.matches_text(&source.decode_cow(bytes)),
                "line {idx} bytes/text whole-word result must match"
            );
        }

        // GBK 日志的整词边界必须基于解码后的字符语义，不能把高字节一律当词字符。
        let mut gbk = tempfile::NamedTempFile::new().unwrap();
        let (encoded, _, _) = encoding_rs::GBK.encode("，ERROR！\nERROR_CODE\n");
        gbk.write_all(&encoded).unwrap();
        gbk.flush().unwrap();
        let gbk_source =
            SourceFile::open(gbk.path(), gbk.path(), false, Some("gbk"), 2).unwrap();
        assert_eq!(search_lines(&gbk_source, &matcher).unwrap(), vec![0]);
    }
}

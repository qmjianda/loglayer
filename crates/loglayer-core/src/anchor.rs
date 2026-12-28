//! 内容锚点与证据摘录：基于源版本字节范围、引文哈希与上下文重定位。
//!
//! 不依赖文件系统或持久化格式；同一源版本字节范围重复计算得到稳定哈希。

use crate::source::SourceFile;

/// 锚点上下文截取的最大字节数。
pub const ANCHOR_CONTEXT_BYTES: usize = 64;

/// 核心内容锚点记录（由宿主映射到协议 `ContentAnchor`）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnchorRecord {
    pub byte_start: u64,
    pub byte_end: u64,
    pub quote_hash: String,
    pub quote: String,
    pub context_before: String,
    pub context_after: String,
    /// 引文/上下文的原始字节（非 UTF-8 源如 GBK/UTF-16 重定位必须使用原始字节，
    /// 不能使用有损 `quote`/`context_*` 文本；旧协议锚点缺省回退对应文本字节）。
    pub quote_raw: Vec<u8>,
    pub context_before_raw: Vec<u8>,
    pub context_after_raw: Vec<u8>,
}

/// 锚点解析结果：精确命中、重定位或悬空。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnchorResolution {
    Exact { byte_start: u64, byte_end: u64 },
    Relocated { byte_start: u64, byte_end: u64 },
    Dangling,
}

impl AnchorResolution {
    pub fn range(&self) -> Option<(u64, u64)> {
        match self {
            AnchorResolution::Exact {
                byte_start,
                byte_end,
            }
            | AnchorResolution::Relocated {
                byte_start,
                byte_end,
            } => Some((*byte_start, *byte_end)),
            AnchorResolution::Dangling => None,
        }
    }

    pub fn is_dangling(&self) -> bool {
        matches!(self, AnchorResolution::Dangling)
    }
}

/// 可复现证据摘录记录（由宿主映射到协议 `EvidenceExcerpt`）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvidenceRecord {
    pub byte_start: u64,
    pub byte_end: u64,
    pub content_hash: String,
    pub text: String,
}

/// 稳定 FNV-1a 64 位哈希（16 位小写十六进制），用于引文/证据内容指纹。
pub fn content_hash(bytes: &[u8]) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in bytes {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
}

fn context_slices(data: &[u8], start: usize, end: usize) -> (&[u8], &[u8]) {
    let before_start = start.saturating_sub(ANCHOR_CONTEXT_BYTES);
    let after_end = (end + ANCHOR_CONTEXT_BYTES).min(data.len());
    (&data[before_start..start], &data[end..after_end])
}

/// 去掉引文尾部属于行尾的 CR（兼容 UTF-8/GBK 单字节 CR 与 UTF-16 LE/BE 码元 CR）。
fn trim_trailing_line_cr(bytes: &[u8]) -> &[u8] {
    if let Some(rest) = bytes.strip_suffix(b"\r\0") {
        return rest;
    }
    if let Some(rest) = bytes.strip_suffix(b"\0\r") {
        return rest;
    }
    if let Some(rest) = bytes.strip_suffix(b"\r") {
        return rest;
    }
    bytes
}

/// 将 CRLF 归一化为 LF（含 UTF-16 LE `0D 00 0A 00` 与 BE `00 0D 00 0A`），
/// 使锚点上下文在换行符表示变化后仍按逻辑内容匹配。
fn normalize_eol(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if i + 3 < bytes.len()
            && bytes[i] == b'\r'
            && bytes[i + 1] == 0
            && bytes[i + 2] == b'\n'
            && bytes[i + 3] == 0
        {
            out.extend_from_slice(b"\n\0");
            i += 4;
        } else if i + 3 < bytes.len()
            && bytes[i] == 0
            && bytes[i + 1] == b'\r'
            && bytes[i + 2] == 0
            && bytes[i + 3] == b'\n'
        {
            out.extend_from_slice(b"\0\n");
            i += 4;
        } else if i + 1 < bytes.len() && bytes[i] == b'\r' && bytes[i + 1] == b'\n' {
            out.push(b'\n');
            i += 2;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    out
}

/// 将归一化 LF 上下文转为 CRLF 变体（含 UTF-16 LE/BE），用于在原始数据中直接搜索。
fn to_crlf_eol(normalized: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(normalized.len() + 16);
    let mut i = 0usize;
    while i < normalized.len() {
        if i + 1 < normalized.len() && normalized[i] == b'\n' && normalized[i + 1] == 0 {
            out.extend_from_slice(b"\r\0\n\0");
            i += 2;
        } else if i + 1 < normalized.len() && normalized[i] == 0 && normalized[i + 1] == b'\n' {
            out.extend_from_slice(b"\0\r\0\n");
            i += 2;
        } else if normalized[i] == b'\n' {
            out.extend_from_slice(b"\r\n");
            i += 1;
        } else {
            out.push(normalized[i]);
            i += 1;
        }
    }
    out
}

/// 上下文比较用归一化：统一 EOL 并丢弃截断在 CRLF 中间时残留的尾部 CR 码元。
fn normalize_context(bytes: &[u8]) -> Vec<u8> {
    let mut normalized = normalize_eol(bytes);
    loop {
        if normalized.ends_with(b"\r\0") || normalized.ends_with(b"\0\r") {
            normalized.truncate(normalized.len() - 2);
        } else if normalized.ends_with(b"\r") {
            normalized.pop();
        } else {
            break;
        }
    }
    normalized
}

fn eol_context_eq(actual: &[u8], expected: &[u8]) -> bool {
    actual == expected || normalize_context(actual) == normalize_context(expected)
}

/// 从字节范围创建锚点；范围越界返回 None。
pub fn anchor_for_range(data: &[u8], byte_start: u64, byte_end: u64) -> Option<AnchorRecord> {
    let start = usize::try_from(byte_start).ok()?;
    let end = usize::try_from(byte_end).ok()?;
    if start > end || end > data.len() {
        return None;
    }
    let quote_bytes = &data[start..end];
    let (before_raw, after_raw) = context_slices(data, start, end);
    Some(AnchorRecord {
        byte_start,
        byte_end,
        quote_hash: content_hash(quote_bytes),
        quote: String::from_utf8_lossy(quote_bytes).into_owned(),
        context_before: String::from_utf8_lossy(before_raw).into_owned(),
        context_after: String::from_utf8_lossy(after_raw).into_owned(),
        quote_raw: quote_bytes.to_vec(),
        context_before_raw: before_raw.to_vec(),
        context_after_raw: after_raw.to_vec(),
    })
}

/// 从源版本某物理行创建锚点（锚定统一行内容语义：不含换行与 CRLF 残留的行尾 CR）。
pub fn anchor_for_line(source: &SourceFile, line: u64) -> Option<AnchorRecord> {
    let (start, end) = source.line_byte_range(line)?;
    let data = source.data();
    let start_usize = usize::try_from(start).ok()?;
    let end_usize = usize::try_from(end).ok()?;
    let content = source.line_content_bytes(&data[start_usize..end_usize]);
    let content_end = start + content.len() as u64;
    anchor_for_range(data, start, content_end)
}

fn find_next(haystack: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    if needle.is_empty() || from > haystack.len() {
        return None;
    }
    memchr::memmem::find(&haystack[from..], needle).map(|offset| from + offset)
}

fn anchor_context<'a>(anchor: &'a AnchorRecord) -> (&'a [u8], &'a [u8]) {
    let before: &[u8] = if anchor.context_before_raw.is_empty() {
        anchor.context_before.as_bytes()
    } else {
        anchor.context_before_raw.as_slice()
    };
    let after: &[u8] = if anchor.context_after_raw.is_empty() {
        anchor.context_after.as_bytes()
    } else {
        anchor.context_after_raw.as_slice()
    };
    (before, after)
}

fn empty_line_before_matches(data: &[u8], pos: usize, expected_before: &[u8]) -> bool {
    let normalized_expected = normalize_context(expected_before);
    if normalized_expected.is_empty() {
        if pos == 0 {
            return true;
        }
        if pos >= 2 {
            let prev_unit = &data[pos - 2..pos];
            if prev_unit == b"\n\0" || prev_unit == b"\0\n" {
                return true;
            }
        }
        let prev = data[pos - 1];
        return prev == b'\n' || prev == b'\r' || prev == 0;
    }
    let window_len = normalized_expected
        .len()
        .saturating_mul(2)
        .saturating_add(8);
    let start = pos.saturating_sub(window_len);
    normalize_context(&data[start..pos]).ends_with(&normalized_expected)
}

fn context_after_matches(data: &[u8], pos: usize, expected_after: &[u8]) -> bool {
    if expected_after.is_empty() {
        return true;
    }
    let normalized_expected = normalize_context(expected_after);
    let window_len = expected_after
        .len()
        .saturating_mul(2)
        .saturating_add(8);
    let end = (pos.saturating_add(window_len)).min(data.len());
    normalize_eol(&data[pos..end]).starts_with(&normalized_expected)
}

fn resolve_empty_line_anchor(data: &[u8], anchor: &AnchorRecord) -> AnchorResolution {
    let (expected_before, expected_after) = anchor_context(anchor);
    if let (Ok(start), Ok(end)) = (
        usize::try_from(anchor.byte_start),
        usize::try_from(anchor.byte_end),
    ) {
        if start == end
            && end <= data.len()
            && empty_line_before_matches(data, start, expected_before)
            && context_after_matches(data, start, expected_after)
        {
            return AnchorResolution::Exact {
                byte_start: anchor.byte_start,
                byte_end: anchor.byte_end,
            };
        }
    }
    // 空行没有引文可搜索：用原上下文后段字节定位候选空行，并校验前上下文后缀，
    // 多个候选无法消歧时悬空，避免静默跳到不同位置；上下文按 EOL 归一化比较。
    let normalized_after = normalize_context(expected_after);
    if normalized_after.is_empty() {
        return AnchorResolution::Dangling;
    }
    let crlf_after = to_crlf_eol(&normalized_after);
    let mut needles: Vec<&[u8]> = Vec::with_capacity(3);
    needles.push(expected_after);
    if normalized_after.as_slice() != expected_after {
        needles.push(&normalized_after);
    }
    if crlf_after.as_slice() != expected_after && crlf_after != normalized_after {
        needles.push(&crlf_after);
    }
    let mut found: Option<usize> = None;
    let mut checked = 0usize;
    for needle in needles {
        if needle.is_empty() || needle.len() > data.len() {
            continue;
        }
        let mut search_from = 0usize;
        while let Some(pos) = find_next(data, needle, search_from) {
            checked += 1;
            if checked > 256 {
                return AnchorResolution::Dangling;
            }
            if empty_line_before_matches(data, pos, expected_before) {
                if let Some(existing) = found {
                    if existing != pos {
                        return AnchorResolution::Dangling;
                    }
                } else {
                    found = Some(pos);
                }
            }
            search_from = pos + 1;
        }
    }
    match found {
        Some(pos) => AnchorResolution::Relocated {
            byte_start: pos as u64,
            byte_end: pos as u64,
        },
        None => AnchorResolution::Dangling,
    }
}

/// 解析锚点：
/// - 原字节范围内容哈希一致 => Exact；
/// - 否则在数据中查找引文（校验引文哈希），结合上下文匹配消除歧义；
/// - 未找到或候选歧义且无上下文匹配 => Dangling（保留原记录，不静默指向其他内容）。
pub fn resolve_anchor(data: &[u8], anchor: &AnchorRecord) -> AnchorResolution {
    if anchor.quote_raw.is_empty() && anchor.quote.is_empty() {
        return resolve_empty_line_anchor(data, anchor);
    }
    if let (Ok(start), Ok(end)) = (
        usize::try_from(anchor.byte_start),
        usize::try_from(anchor.byte_end),
    ) {
        if start <= end && end <= data.len() && content_hash(&data[start..end]) == anchor.quote_hash {
            return AnchorResolution::Exact {
                byte_start: anchor.byte_start,
                byte_end: anchor.byte_end,
            };
        }
    }

    let raw_needle: &[u8] = if anchor.quote_raw.is_empty() {
        anchor.quote.as_bytes()
    } else {
        anchor.quote_raw.as_slice()
    };
    // 兼容旧版持久化锚点（CRLF 行尾 CR 混入引文）：按逻辑行内容搜索，去掉尾部行尾 CR。
    let needle = trim_trailing_line_cr(raw_needle);
    if needle.is_empty() {
        return resolve_empty_line_anchor(data, anchor);
    }
    if needle.len() > data.len() {
        return AnchorResolution::Dangling;
    }
    let expected_before: &[u8] = if anchor.context_before_raw.is_empty() {
        anchor.context_before.as_bytes()
    } else {
        anchor.context_before_raw.as_slice()
    };
    let expected_after: &[u8] = if anchor.context_after_raw.is_empty() {
        anchor.context_after.as_bytes()
    } else {
        anchor.context_after_raw.as_slice()
    };

    let mut best: Option<(u8, usize)> = None;
    let mut tied = false;
    let mut search_from = 0usize;
    let mut checked = 0usize;
    while let Some(pos) = find_next(data, needle, search_from) {
        checked += 1;
        if checked > 256 {
            tied = true;
            break;
        }
        let end = pos + needle.len();
        let (before, after) = context_slices(data, pos, end);
        let mut score = 0u8;
        if !expected_before.is_empty() && eol_context_eq(before, expected_before) {
            score += 1;
        }
        if !expected_after.is_empty() && eol_context_eq(after, expected_after) {
            score += 1;
        }
        match best {
            None => best = Some((score, pos)),
            Some((best_score, _)) if score > best_score => best = Some((score, pos)),
            Some((best_score, _)) if score == best_score => tied = true,
            _ => {}
        }
        search_from = pos + 1;
    }

    match best {
        Some((score, pos)) if !(score == 0 && tied) => AnchorResolution::Relocated {
            byte_start: pos as u64,
            byte_end: (pos + needle.len()) as u64,
        },
        _ => AnchorResolution::Dangling,
    }
}

/// 生成证据摘录：范围越界返回 None。
pub fn evidence_for_range(
    data: &[u8],
    byte_start: u64,
    byte_end: u64,
) -> Option<EvidenceRecord> {
    let start = usize::try_from(byte_start).ok()?;
    let end = usize::try_from(byte_end).ok()?;
    if start > end || end > data.len() {
        return None;
    }
    let slice = &data[start..end];
    Some(EvidenceRecord {
        byte_start,
        byte_end,
        content_hash: content_hash(slice),
        text: String::from_utf8_lossy(slice).into_owned(),
    })
}

/// 校验已生成证据摘录是否仍与给定源数据一致。
pub fn verify_evidence(data: &[u8], evidence: &EvidenceRecord) -> bool {
    let (Ok(start), Ok(end)) = (
        usize::try_from(evidence.byte_start),
        usize::try_from(evidence.byte_end),
    ) else {
        return false;
    };
    if start > end || end > data.len() {
        return false;
    }
    content_hash(&data[start..end]) == evidence.content_hash
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::compute_plan;
    use crate::layers::{LayerSpec, SearchConfig};
    use crate::source::SourceFile;
    use serde_json::json;

    fn memory_source(content: &[u8]) -> SourceFile {
        SourceFile::from_memory("memory.log", content.to_vec(), None, 1).unwrap()
    }

    #[test]
    fn memory_source_supports_index_query_without_filesystem() {
        let source = memory_source(b"2026-01-01 INFO alpha\n2026-01-01 ERROR beta\n");
        assert_eq!(source.line_count(), 2);
        assert_eq!(source.read_physical(1).as_deref(), Some("2026-01-01 ERROR beta"));
        let layer = LayerSpec {
            id: "f".into(),
            kind: "FILTER".into(),
            name: "f".into(),
            enabled: true,
            config: json!({"query": "ERROR", "regex": false})
                .as_object()
                .unwrap()
                .clone(),
        };
        let search = SearchConfig {
            query: "beta".into(),
            regex: false,
            case_sensitive: false,
            whole_word: false,
            mode: "highlight".into(),
            include_hidden: false,
        };
        let plan = compute_plan(&source, &[layer], Some(&search), None).unwrap();
        assert_eq!(plan.visible_len, 1);
        assert_eq!(plan.matches.count(), 1);
    }

    #[test]
    fn cutoff_view_ignores_appends_while_latest_sees_them() {
        use std::io::Write;
        let mut file = tempfile::NamedTempFile::new().unwrap();
        file.write_all(b"line1\nline2\n").unwrap();
        file.flush().unwrap();
        let first = SourceFile::open(file.path(), file.path(), false, None, 1).unwrap();
        let cutoff_len = first.size;
        let view = first.cutoff_view(cutoff_len, 1);
        assert_eq!(view.cutoff_bytes, Some(cutoff_len));
        assert_eq!(view.line_count(), 2);

        let mut append = std::fs::OpenOptions::new()
            .append(true)
            .open(file.path())
            .unwrap();
        append.write_all(b"line3\nline4\n").unwrap();
        append.flush().unwrap();
        let latest = SourceFile::open(file.path(), file.path(), false, None, 2).unwrap();
        assert_eq!(latest.cutoff_bytes, None);
        assert_eq!(latest.line_count(), 4);
        assert_eq!(view.line_count(), 2);
        assert_eq!(view.read_physical(1).as_deref(), Some("line2"));
        assert_eq!(latest.read_physical(3).as_deref(), Some("line4"));
        assert_eq!(
            view.line_of_byte_offset(view.line_byte_range(1).unwrap().0),
            Some(1)
        );
    }

    #[test]
    fn anchor_survives_append_and_relocates_after_head_insert() {
        let original = b"alpha\nneedle line\nomega\n";
        let source = memory_source(original);
        let (start, end) = source.line_byte_range(1).unwrap();
        let anchor = anchor_for_range(original, start, end).unwrap();
        assert_eq!(anchor.quote, "needle line");
        assert_eq!(
            resolve_anchor(original, &anchor),
            AnchorResolution::Exact {
                byte_start: start,
                byte_end: end
            }
        );

        let appended = b"alpha\nneedle line\nomega\ntail\n";
        assert_eq!(
            resolve_anchor(appended, &anchor),
            AnchorResolution::Exact {
                byte_start: start,
                byte_end: end
            }
        );

        let inserted = b"HEADER_START\nnew first line\nalpha\nneedle line\nomega\n";
        match resolve_anchor(inserted, &anchor) {
            AnchorResolution::Relocated {
                byte_start,
                byte_end,
            } => {
                assert_eq!(
                    &inserted[byte_start as usize..byte_end as usize],
                    b"needle line"
                );
            }
            other => panic!("expected relocated, got {other:?}"),
        }
    }

    #[test]
    fn empty_line_anchor_relocates_instead_of_matching_stale_empty_slice() {
        let original = b"alpha\n\nomega\n";
        let source = memory_source(original);
        let (start, end) = source.line_byte_range(1).unwrap();
        assert_eq!((start, end), (6, 6), "空行锚点是空字节范围");
        let anchor = anchor_for_range(original, start, end).unwrap();
        assert!(anchor.quote.is_empty());
        assert_eq!(
            resolve_anchor(original, &anchor),
            AnchorResolution::Exact {
                byte_start: 6,
                byte_end: 6
            }
        );

        let inserted = b"header\nalpha\n\nomega\n";
        assert_eq!(
            resolve_anchor(inserted, &anchor),
            AnchorResolution::Relocated {
                byte_start: 13,
                byte_end: 13
            },
            "空行锚点不得因空切片哈希恒等而停留在旧偏移"
        );

        let rewritten = b"alpha\nX\nomega\n";
        assert_eq!(
            resolve_anchor(rewritten, &anchor),
            AnchorResolution::Dangling,
            "空行被非空内容替换时必须悬空，不得静默标记其他行"
        );
    }

    #[test]
    fn anchor_becomes_dangling_when_content_replaced_without_quote_match() {
        let original = b"alpha\nneedle line\nomega\n";
        let source = memory_source(original);
        let (start, end) = source.line_byte_range(1).unwrap();
        let anchor = anchor_for_range(original, start, end).unwrap();
        let rewritten = b"alpha\ncompletely different\nomega\n";
        assert_eq!(
            resolve_anchor(rewritten, &anchor),
            AnchorResolution::Dangling
        );
        assert!(resolve_anchor(rewritten, &anchor).is_dangling());
        assert_eq!(resolve_anchor(rewritten, &anchor).range(), None);
    }

    #[test]
    fn ambiguous_relocation_without_context_match_is_dangling() {
        let original = b"prefix\nsame line\nsuffix\n";
        let anchor = anchor_for_range(original, 7, 16).unwrap();
        assert_eq!(anchor.quote, "same line");
        // 两个候选，且上下文都不匹配原上下文 -> 不静默选择
        let ambiguous = b"xxxxxxsame lineyyyy\nzzzzzzsame linewwww\n";
        assert_eq!(
            resolve_anchor(ambiguous, &anchor),
            AnchorResolution::Dangling
        );
    }

    #[test]
    fn non_utf8_anchor_relocates_using_raw_quote_and_context() {
        // 非 UTF-8 源（如 GBK 中文字节）：引文/上下文含非法 UTF-8 字节，重定位必须基于原始字节哈希与原始上下文。
        let raw_line = b"\x81\x82\xc4\xe3\xba\xc3"; // 非法 UTF-8 的原始字节行
        let original = b"prefixX\n\x81\x82\xc4\xe3\xba\xc3\nmiddle\nprefixY\n\x81\x82\xc4\xe3\xba\xc3\nomega\n";
        let second_start = original
            .windows(raw_line.len())
            .enumerate()
            .filter(|(_, window)| *window == raw_line.as_slice())
            .nth(1)
            .map(|(index, _)| index)
            .unwrap();
        let anchor = anchor_for_range(
            original,
            second_start as u64,
            (second_start + raw_line.len()) as u64,
        )
        .unwrap();
        assert_eq!(resolve_anchor(original, &anchor), AnchorResolution::Exact {
            byte_start: second_start as u64,
            byte_end: (second_start + raw_line.len()) as u64,
        });

        let mut inserted = b"HEADER_START\nnew first line\n".to_vec();
        inserted.extend_from_slice(original);
        let expected_start = second_start + (inserted.len() - original.len());
        let expected_end = expected_start + raw_line.len();
        assert_eq!(
            resolve_anchor(&inserted, &anchor),
            AnchorResolution::Relocated {
                byte_start: expected_start as u64,
                byte_end: expected_end as u64,
            },
            "非 UTF-8 引文应能按原始字节与上下文重定位到第二次出现的行"
        );
    }

    #[test]
    fn crlf_line_anchor_excludes_cr_and_relocates_across_line_ending_normalization() {
        let original = b"alpha\r\nneedle line\r\nomega\r\n";
        let source = memory_source(original);
        let anchor = anchor_for_line(&source, 1).unwrap();
        let (start, end_with_cr) = source.line_byte_range(1).unwrap();
        assert_eq!(
            (anchor.byte_start, anchor.byte_end),
            (start, end_with_cr - 1),
            "行锚点应使用统一行内容语义，不包含行尾 CR"
        );
        assert_eq!(anchor.quote, "needle line");
        assert_eq!(anchor.quote_hash, content_hash(b"needle line"));
        assert_eq!(
            resolve_anchor(original, &anchor),
            AnchorResolution::Exact {
                byte_start: start,
                byte_end: end_with_cr - 1,
            }
        );

        let head_inserted_crlf = b"header\r\nalpha\r\nneedle line\r\nomega\r\n";
        let expected_start = "header\r\nalpha\r\n".len() as u64;
        assert_eq!(
            resolve_anchor(head_inserted_crlf, &anchor),
            AnchorResolution::Relocated {
                byte_start: expected_start,
                byte_end: expected_start + "needle line".len() as u64,
            }
        );

        // CRLF -> LF 归一化：仅换行表示变化时书签锚点应仍能重定位到原内容行
        let normalized = b"header\nalpha\nneedle line\nomega\n";
        let expected_start = "header\nalpha\n".len() as u64;
        assert_eq!(
            resolve_anchor(normalized, &anchor),
            AnchorResolution::Relocated {
                byte_start: expected_start,
                byte_end: expected_start + "needle line".len() as u64,
            }
        );
    }

    #[test]
    fn crlf_anchor_context_disambiguates_duplicate_lines_after_eol_normalization() {
        let original = b"ctxA\r\nsame line\r\nctxB\r\nmid\r\nctxC\r\nsame line\r\nctxD\r\n";
        let source = memory_source(original);
        let anchor = anchor_for_line(&source, 5).unwrap();
        let normalized = b"ctxA\nsame line\nctxB\nmid\nctxC\nsame line\nctxD\n";
        let expected_start = "ctxA\nsame line\nctxB\nmid\nctxC\n".len() as u64;
        assert_eq!(
            resolve_anchor(normalized, &anchor),
            AnchorResolution::Relocated {
                byte_start: expected_start,
                byte_end: expected_start + "same line".len() as u64,
            },
            "重复行必须使用 EOL 归一化后的上下文消歧"
        );
    }

    #[test]
    fn crlf_empty_line_anchor_relocates_across_line_ending_normalization() {
        let original = b"alpha\r\n\r\nomega\r\n";
        let source = memory_source(original);
        let anchor = anchor_for_line(&source, 1).unwrap();
        assert_eq!(anchor.quote, "");
        assert_eq!(anchor.byte_start, anchor.byte_end);
        assert_eq!(
            resolve_anchor(original, &anchor),
            AnchorResolution::Exact {
                byte_start: anchor.byte_start,
                byte_end: anchor.byte_end,
            }
        );
        let normalized = b"header\nalpha\n\nomega\n";
        let expected = "header\nalpha\n".len() as u64;
        assert_eq!(
            resolve_anchor(normalized, &anchor),
            AnchorResolution::Relocated {
                byte_start: expected,
                byte_end: expected,
            }
        );

        let lf_source = memory_source(b"alpha\n\nomega\n");
        let lf_anchor = anchor_for_line(&lf_source, 1).unwrap();
        let crlf = b"header\r\nalpha\r\n\r\nomega\r\n";
        let expected = "header\r\nalpha\r\n".len() as u64;
        assert_eq!(
            resolve_anchor(crlf, &lf_anchor),
            AnchorResolution::Relocated {
                byte_start: expected,
                byte_end: expected,
            },
            "LF 空行锚点在 CRLF 文件中同样应可重定位"
        );
    }

    #[test]
    fn legacy_crlf_anchor_with_trailing_cr_relocates_after_eol_normalization() {
        let original = b"alpha\r\nneedle line\r\nomega\r\n";
        let source = memory_source(original);
        let (start, end_with_cr) = source.line_byte_range(1).unwrap();
        let legacy = anchor_for_range(original, start, end_with_cr).unwrap();
        assert_eq!(legacy.quote, "needle line\r");
        let normalized = b"header\nalpha\nneedle line\nomega\n";
        let expected_start = "header\nalpha\n".len() as u64;
        assert_eq!(
            resolve_anchor(normalized, &legacy),
            AnchorResolution::Relocated {
                byte_start: expected_start,
                byte_end: expected_start + "needle line".len() as u64,
            },
            "旧版持久化锚点（引文含尾 CR）在换行符归一化后仍应可重定位"
        );

        let empty_original = b"alpha\r\n\r\nomega\r\n";
        let empty_source = memory_source(empty_original);
        let (start, end_with_cr) = empty_source.line_byte_range(1).unwrap();
        let legacy_empty = anchor_for_range(empty_original, start, end_with_cr).unwrap();
        assert_eq!(legacy_empty.quote, "\r");
        assert_eq!(
            resolve_anchor(b"alpha\n\nomega\n", &legacy_empty),
            AnchorResolution::Relocated {
                byte_start: 6,
                byte_end: 6,
            }
        );
    }

    #[test]
    fn utf16_crlf_line_anchor_relocates_across_line_ending_normalization() {
        fn utf16le(text: &str) -> Vec<u8> {
            text.encode_utf16().flat_map(|unit| unit.to_le_bytes()).collect()
        }
        let original = utf16le("alpha\r\nneedle line\r\nomega\r\n");
        let source =
            SourceFile::from_memory("u16.log", original.clone(), Some("utf-16-le"), 1).unwrap();
        let anchor = anchor_for_line(&source, 1).unwrap();
        assert_eq!(anchor.quote_raw, utf16le("needle line"));
        assert_eq!(
            resolve_anchor(&original, &anchor),
            AnchorResolution::Exact {
                byte_start: anchor.byte_start,
                byte_end: anchor.byte_end,
            }
        );
        let normalized = utf16le("header\nalpha\nneedle line\nomega\n");
        let expected_start = utf16le("header\nalpha\n").len() as u64;
        assert_eq!(
            resolve_anchor(&normalized, &anchor),
            AnchorResolution::Relocated {
                byte_start: expected_start,
                byte_end: expected_start + utf16le("needle line").len() as u64,
            }
        );
    }

    #[test]
    fn evidence_excerpt_hash_is_reproducible_and_stable_after_source_changes() {
        let data = b"first line\nsecond line\nthird line\n";
        let a = evidence_for_range(data, 11, 22).unwrap();
        let b = evidence_for_range(data, 11, 22).unwrap();
        assert_eq!(a, b);
        assert_eq!(a.text, "second line");
        assert_eq!(a.content_hash, content_hash(b"second line"));
        assert!(verify_evidence(data, &a));

        let changed = b"first line\nSECOND line\nthird line\n";
        assert!(!verify_evidence(changed, &a));
        // 证据记录本身不随源变化或不存在而变化
        assert_eq!(a.content_hash, content_hash(b"second line"));
        assert_eq!(evidence_for_range(data, 0, (data.len() + 1) as u64), None);
    }
}

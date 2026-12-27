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

/// 从源版本某物理行创建锚点（默认锚定整行内容，不含换行）。
pub fn anchor_for_line(source: &SourceFile, line: u64) -> Option<AnchorRecord> {
    let (start, end) = source.line_byte_range(line)?;
    anchor_for_range(source.data(), start, end)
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
    if expected_before.is_empty() {
        if pos == 0 {
            return true;
        }
        let prev = data[pos - 1];
        return prev == b'\n' || prev == b'\r' || prev == 0;
    }
    let start = pos.saturating_sub(ANCHOR_CONTEXT_BYTES);
    data[start..pos].ends_with(expected_before)
}

fn resolve_empty_line_anchor(data: &[u8], anchor: &AnchorRecord) -> AnchorResolution {
    let (expected_before, expected_after) = anchor_context(anchor);
    if let (Ok(start), Ok(end)) = (
        usize::try_from(anchor.byte_start),
        usize::try_from(anchor.byte_end),
    ) {
        if start == end && end <= data.len() {
            let (before, after) = context_slices(data, start, start);
            let before_ok = if expected_before.is_empty() {
                start == 0 || empty_line_before_matches(data, start, expected_before)
            } else {
                before.ends_with(expected_before)
            };
            if before_ok && after.starts_with(expected_after) {
                return AnchorResolution::Exact {
                    byte_start: anchor.byte_start,
                    byte_end: anchor.byte_end,
                };
            }
        }
    }
    // 空行没有引文可搜索：用原上下文后段字节定位候选空行，并校验前上下文后缀，
    // 多个候选无法消歧时悬空，避免静默跳到不同位置。
    if expected_after.is_empty() || expected_after.len() > data.len() {
        return AnchorResolution::Dangling;
    }
    let mut found: Option<usize> = None;
    let mut search_from = 0usize;
    let mut checked = 0usize;
    while let Some(pos) = find_next(data, expected_after, search_from) {
        checked += 1;
        if checked > 256 {
            return AnchorResolution::Dangling;
        }
        if empty_line_before_matches(data, pos, expected_before) {
            if found.is_some() {
                return AnchorResolution::Dangling;
            }
            found = Some(pos);
        }
        search_from = pos + 1;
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

    let needle: &[u8] = if anchor.quote_raw.is_empty() {
        anchor.quote.as_bytes()
    } else {
        anchor.quote_raw.as_slice()
    };
    if needle.is_empty() || needle.len() > data.len() {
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
        if !expected_before.is_empty() && before == expected_before {
            score += 1;
        }
        if !expected_after.is_empty() && after == expected_after {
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

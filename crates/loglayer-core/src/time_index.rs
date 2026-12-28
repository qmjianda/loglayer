//! 块级时间摘要与时间戳解析：供时间范围过滤跳过不可能命中的字节块，并复用跨查询摘要。

use crate::cancel::{CancelToken, ProgressCallback};
use crate::source::{ChunkRange, CoreError, SourceFile};
use crate::time::parse_unix_text;
use chrono::NaiveDateTime;
use rayon::prelude::*;
use regex::Regex;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, OnceLock};

pub type TimeSummaryMap = BTreeMap<String, Arc<Vec<BlockTimeSummary>>>;

/// 会话级块时间摘要缓存条目：携带构建摘要的源版本，防止旧版本在途任务污染新版本。
#[derive(Debug, Clone)]
pub struct CachedTimeSummary {
    pub generation: u64,
    pub blocks: Arc<Vec<BlockTimeSummary>>,
}

pub type TimeSummaryCache = Arc<Mutex<BTreeMap<String, CachedTimeSummary>>>;

pub fn empty_time_summary_cache() -> TimeSummaryCache {
    Arc::new(Mutex::new(BTreeMap::new()))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockTimeSummary {
    pub line_start: u64,
    pub line_end: u64,
    pub min_ts: Option<NaiveDateTime>,
    pub max_ts: Option<NaiveDateTime>,
    pub parsed_lines: u64,
    pub total_lines: u64,
}

impl BlockTimeSummary {
    /// 根据摘要判断该块内是否不存在任何可能命中的行（仅用于 AND 条件中的时间条件；跳过安全）。
    pub fn range_impossible(
        &self,
        start: Option<NaiveDateTime>,
        end: Option<NaiveDateTime>,
        exclude_outside_range: bool,
    ) -> bool {
        if start.is_none() && end.is_none() {
            return false;
        }
        // 缺失时间戳的行在 exclude_outside_range=false 时会被纳入，必须扫描。
        if !exclude_outside_range && self.parsed_lines != self.total_lines {
            return false;
        }
        let (Some(min_ts), Some(max_ts)) = (self.min_ts, self.max_ts) else {
            // 全部行缺失/无法解析：exclude=true 时全不匹配，可跳过；否则全匹配，不可跳过。
            return exclude_outside_range;
        };
        if let Some(start_ts) = start {
            if max_ts < start_ts {
                return true;
            }
        }
        if let Some(end_ts) = end {
            if min_ts > end_ts {
                return true;
            }
        }
        false
    }
}

/// 归一化 `TIME_RANGE_FILTER.time_format` 为块时间摘要缓存键：iso/standard/unix/auto。
pub fn time_format_key(time_format: &str) -> &'static str {
    match time_format {
        "iso" => "iso",
        "standard" => "standard",
        "unix" => "unix",
        _ => "auto",
    }
}

fn unix_regex() -> &'static Regex {
    static UNIX_RE: OnceLock<Regex> = OnceLock::new();
    UNIX_RE.get_or_init(|| Regex::new(r"(?:^|\D)(\d{13}|\d{10})(?:\D|$)").expect("valid unix regex"))
}

/// 按 TIME_RANGE_FILTER 的 time_format 语义提取行内时间戳；未知/缺失回退自动格式。
pub fn parse_time_for_filter(content: &str, time_format: &str) -> Option<NaiveDateTime> {
    match time_format_key(time_format) {
        "unix" => {
            let captures = unix_regex().captures(content)?;
            let matched = captures.get(1)?;
            parse_unix_text(matched.as_str())
        }
        "iso" => crate::time::extract_iso_timestamp_fast(content),
        "standard" => crate::time::extract_standard_timestamp_fast(content),
        _ => crate::time::extract_auto_timestamp_fast(content),
    }
}

/// 并行按块构建时间摘要；调用方负责按源版本缓存结果。
pub fn build_chunk_time_summaries(
    source: &SourceFile,
    format_key: &str,
    cancel: Option<&CancelToken>,
) -> Result<Vec<BlockTimeSummary>, CoreError> {
    build_chunk_time_summaries_with_progress(source, format_key, cancel, None)
}

fn summarize_range(
    source: &SourceFile,
    range: &ChunkRange<'_>,
    format: &str,
    cancel: Option<&CancelToken>,
) -> Result<BlockTimeSummary, CoreError> {
    let lb = source.index.line_break;
    let mut summary = BlockTimeSummary {
        line_start: range.line_start,
        line_end: range.line_end,
        min_ts: None,
        max_ts: None,
        parsed_lines: 0,
        total_lines: 0,
    };
    let mut counter = 0usize;
    for (_, raw) in SourceFile::chunk_iter(range.bytes, range.line_start, lb) {
        if let Some(token) = cancel {
            if counter % 4096 == 0 {
                token.check()?;
            }
        }
        counter += 1;
        summary.total_lines += 1;
        let content = source.decode_cow(raw);
        if let Some(ts) = parse_time_for_filter(&content, format) {
            summary.parsed_lines += 1;
            summary.min_ts = Some(match summary.min_ts {
                Some(current) => current.min(ts),
                None => ts,
            });
            summary.max_ts = Some(match summary.max_ts {
                Some(current) => current.max(ts),
                None => ts,
            });
        }
    }
    Ok(summary)
}

pub fn build_chunk_time_summaries_with_progress(
    source: &SourceFile,
    format_key: &str,
    cancel: Option<&CancelToken>,
    progress: Option<ProgressCallback<'_>>,
) -> Result<Vec<BlockTimeSummary>, CoreError> {
    if let Some(token) = cancel {
        token.check()?;
    }
    let format = time_format_key(format_key);
    let ranges = source.chunk_ranges_from(0);
    let total_chunks = ranges.len().max(1) as f32;
    let completed = std::sync::atomic::AtomicUsize::new(0);
    let built: Result<Vec<BlockTimeSummary>, CoreError> = crate::parallel::install(|| {
        ranges
            .par_iter()
            .map(|range| {
                if let Some(token) = cancel {
                    token.check()?;
                }
                let summary = summarize_range(source, range, format, cancel)?;
                let done = completed.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
                if let Some(callback) = progress {
                    callback((done as f32 / total_chunks).min(1.0));
                }
                Ok(summary)
            })
            .collect()
    });
    let mut summaries = built?;
    if let Some(token) = cancel {
        token.check()?;
    }
    summaries.sort_by_key(|item| item.line_start);
    Ok(summaries)
}

/// 追加版本上延续已有块时间摘要：保留旧末块之前的块，只重算旧末块（其字节尾部可能增长）及之后的新块；
/// 结果与全量构建一致，无法确认前缀对齐时回退全量构建。
pub fn extend_chunk_time_summaries(
    existing: &[BlockTimeSummary],
    source: &SourceFile,
    format_key: &str,
    cancel: Option<&CancelToken>,
) -> Result<Vec<BlockTimeSummary>, CoreError> {
    if let Some(token) = cancel {
        token.check()?;
    }
    let format = time_format_key(format_key);
    let ranges = source.chunk_ranges_from(0);
    if ranges.is_empty() {
        return Ok(Vec::new());
    }
    if existing.len() > ranges.len() || existing.is_empty() {
        return build_chunk_time_summaries(source, format_key, cancel);
    }
    let start_block = existing.len().saturating_sub(1).min(ranges.len() - 1);
    if existing[..start_block]
        .iter()
        .zip(ranges.iter())
        .any(|(summary, range)| summary.line_start != range.line_start)
    {
        return build_chunk_time_summaries(source, format_key, cancel);
    }
    let tail = crate::parallel::install(|| {
        ranges[start_block..]
            .par_iter()
            .map(|range| {
                if let Some(token) = cancel {
                    token.check()?;
                }
                summarize_range(source, range, format, cancel)
            })
            .collect::<Result<Vec<_>, _>>()
    })?;
    let mut summaries = existing[..start_block].to_vec();
    summaries.extend(tail);
    if let Some(token) = cancel {
        token.check()?;
    }
    summaries.sort_by_key(|item| item.line_start);
    Ok(summaries)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn source_of(content: &str) -> SourceFile {
        let mut f = tempfile::NamedTempFile::new().unwrap();
        f.write_all(content.as_bytes()).unwrap();
        f.flush().unwrap();
        SourceFile::open(f.path(), f.path(), false, None, 1).unwrap()
    }

    #[test]
    fn time_format_restricts_timestamp_patterns() {
        use crate::time_index::parse_time_for_filter;
        let iso_time = parse_time_for_filter("2024-06-01T12:00:00 INFO iso", "iso");
        assert!(iso_time.is_some());
        assert!(parse_time_for_filter("2024-06-01T20:00:00+08:00 INFO offset", "iso").is_some());
        assert!(parse_time_for_filter("2024-06-01 12:00:00 INFO standard", "iso").is_none());
        assert!(parse_time_for_filter("1705312245 INFO unix", "iso").is_none());

        assert!(parse_time_for_filter("2024-06-01 12:00:00 INFO standard", "standard").is_some());
        assert!(parse_time_for_filter("2024-06-01 12:00:00,123 INFO log4j", "standard").is_some());
        assert!(parse_time_for_filter("2024-06-01 12:00:00.123 INFO ms", "standard").is_some());
        assert!(parse_time_for_filter("2024-06-01T12:00:00 INFO iso", "standard").is_none());
        assert!(parse_time_for_filter("1705312245 INFO unix", "standard").is_none());

        assert!(parse_time_for_filter("1705312245 INFO unix", "unix").is_some());
        assert!(parse_time_for_filter("2024-06-01 12:00:00 INFO standard", "unix").is_none());
        assert!(parse_time_for_filter("2024-06-01T12:00:00 INFO iso", "unix").is_none());

        for format in ["auto", "bogus", ""] {
            assert!(parse_time_for_filter("2024-06-01T12:00:00 INFO iso", format).is_some());
            assert!(parse_time_for_filter("2024-06-01 12:00:00 INFO standard", format).is_some());
            assert!(parse_time_for_filter("01/15/2024 10:30:45 INFO us", format).is_some());
            assert!(parse_time_for_filter("1705312245 INFO unix", format).is_some());
        }
    }

    #[test]
    fn block_summary_detects_out_of_range_and_missing_timestamps() {
        let src = source_of(
            "2024-01-15 10:00:00 a\n2024-01-15 10:05:00 b\nmissing line\n",
        );
        let blocks = build_chunk_time_summaries(&src, "auto", None).unwrap();
        assert_eq!(blocks.len(), 1);
        let block = &blocks[0];
        assert_eq!(block.total_lines, 3);
        assert_eq!(block.parsed_lines, 2);
        assert!(block.min_ts.unwrap() < block.max_ts.unwrap());

        let start = crate::time::parse_datetime_text("2024-01-15 11:00:00");
        let end = None;
        // exclude=true：缺失行也不匹配，整块不可能命中
        assert!(block.range_impossible(start, end, true));
        // exclude=false：缺失行会匹配，不能跳过
        assert!(!block.range_impossible(start, end, false));

        let start2 = crate::time::parse_datetime_text("2024-01-15 09:00:00");
        let end2 = crate::time::parse_datetime_text("2024-01-15 09:30:00");
        // 存在缺失时间戳行时，exclude=false 会把缺失行纳入，不能跳过
        assert!(!block.range_impossible(start2, end2, false));
        assert!(block.range_impossible(start2, end2, true));
        let start3 = crate::time::parse_datetime_text("2024-01-15 10:01:00");
        let end3 = crate::time::parse_datetime_text("2024-01-15 10:02:00");
        // 缺失行存在，exclude=false 时不可跳过；exclude=true 时块内可能命中 b
        assert!(!block.range_impossible(start3, end3, false));
        assert!(!block.range_impossible(start3, end3, true));

        // 仅缺失时间戳的块
        let missing = source_of("no timestamp here\nstill none\n");
        let blocks = build_chunk_time_summaries(&missing, "auto", None).unwrap();
        assert!(blocks[0].range_impossible(start, end, true));
        assert!(!blocks[0].range_impossible(start, end, false));
    }

    #[test]
    fn unix_format_summary_extracts_seconds_and_millis() {
        let src = source_of(
            "event at 1700000000 start\nevent at 1700000100000 ms\nno timestamp\n",
        );
        let blocks = build_chunk_time_summaries(&src, "unix", None).unwrap();
        assert_eq!(blocks[0].parsed_lines, 2);
        assert_eq!(
            parse_time_for_filter("ts=1700000000", "unix"),
            crate::time::parse_unix_text("1700000000")
        );
        assert_eq!(
            parse_time_for_filter("ts=1700000100000", "unix"),
            crate::time::parse_unix_text("1700000100000")
        );
        let start = crate::time::parse_datetime_text("2023-11-15 00:00:00");
        assert!(blocks[0].range_impossible(start, None, true));
    }

    #[test]
    fn fast_timestamp_extraction_accepts_whitespace_runs_and_resyncs_after_digit_prefix() {
        use crate::time_index::parse_time_for_filter;
        let base = crate::time::parse_datetime_text("2024-01-15 10:30:45").unwrap();
        let with_ms = base + chrono::Duration::milliseconds(123);
        for line in [
            "2024-01-15  10:30:45 INFO double space",
            "2024-01-15\t10:30:45 INFO tab separator",
        ] {
            assert_eq!(parse_time_for_filter(line, "auto"), Some(base), "{line}");
            assert_eq!(parse_time_for_filter(line, "standard"), Some(base), "{line}");
        }
        assert_eq!(
            parse_time_for_filter("2024-01-15   10:30:45.123 INFO ms", "standard"),
            Some(with_ms)
        );
        assert_eq!(
            parse_time_for_filter("2024-01-15   10:30:45.123 INFO ms", "auto"),
            Some(with_ms)
        );
        assert_eq!(
            parse_time_for_filter("01/15/2024   10:30:45 INFO us spaces", "auto"),
            Some(base)
        );
        // 与内置正则/旧实现一致的未锚定匹配：数字前缀不应吞掉后续合法时间戳并降级为 1900 时间。
        assert_eq!(
            parse_time_for_filter("12024-01-15 10:30:45 INFO adjacent digit", "auto"),
            Some(base)
        );
        assert_eq!(
            parse_time_for_filter("12024-01-15 10:30:45 INFO adjacent digit", "standard"),
            Some(base)
        );
        assert_eq!(
            parse_time_for_filter("12024-01-15T10:30:45Z INFO adjacent digit", "iso"),
            Some(base)
        );
    }

    #[test]
    fn cancelled_summary_build_returns_error() {
        let src = source_of("2024-01-15 10:00:00 a\n");
        let token = CancelToken::new();
        token.cancel();
        let err = build_chunk_time_summaries(&src, "auto", Some(&token)).unwrap_err();
        assert!(matches!(err, CoreError::Cancelled));
        let _ = TimeSummaryCache::default();
    }
}

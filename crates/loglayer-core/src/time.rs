//! 日志时间戳解析（对齐现有常见格式、Unix 与自定义格式语义）。

use chrono::{DateTime, Duration, NaiveDate, NaiveDateTime, NaiveTime, Utc};
use regex::Regex;
use std::sync::OnceLock;

fn common_patterns() -> &'static [Regex] {
    static PATTERNS: OnceLock<Vec<Regex>> = OnceLock::new();
    PATTERNS.get_or_init(|| {
        [
            r"(\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(?:[.,]\d+)?(?:Z|[+-]\d{2}:?\d{2})?)",
            r"(\d{4}-\d{2}-\d{2}\s+\d{2}:\d{2}:\d{2}(?:[.,]\d+)?)",
            r"(\d{2}/\d{2}/\d{4}\s+\d{2}:\d{2}:\d{2})",
            r"(\d{2}:\d{2}:\d{2})",
            r"(?:\b|^)(\d{13}|\d{10})(?:\b|$)",
        ]
        .iter()
        .map(|p| Regex::new(p).unwrap())
        .collect()
    })
}

fn parse_offset(s: &str) -> Option<(i64, &str)> {
    let trimmed = s.trim();
    let bytes = trimmed.as_bytes();
    let n = bytes.len();
    if n == 0 {
        return None;
    }
    if matches!(bytes[n - 1], b'Z' | b'z') {
        return Some((0, &trimmed[..n - 1]));
    }
    // 仅在确认尾部（ASCII）时区标记后再切片；避免非 ASCII 文本在固定字节偏移处触发 UTF-8 边界 panic。
    if n >= 6 {
        let sign = match bytes[n - 6] {
            b'+' => 1i64,
            b'-' => -1i64,
            _ => 0,
        };
        if sign != 0
            && bytes[n - 3] == b':'
            && bytes[n - 5].is_ascii_digit()
            && bytes[n - 4].is_ascii_digit()
            && bytes[n - 2].is_ascii_digit()
            && bytes[n - 1].is_ascii_digit()
        {
            let hh = i64::from((bytes[n - 5] - b'0') * 10 + (bytes[n - 4] - b'0'));
            let mm = i64::from((bytes[n - 2] - b'0') * 10 + (bytes[n - 1] - b'0'));
            return Some((sign * (hh * 3600 + mm * 60), &trimmed[..n - 6]));
        }
    }
    if n >= 5 {
        let sign = match bytes[n - 5] {
            b'+' => 1i64,
            b'-' => -1i64,
            _ => 0,
        };
        if sign != 0 && bytes[n - 4..].iter().all(u8::is_ascii_digit) {
            let hh = i64::from((bytes[n - 4] - b'0') * 10 + (bytes[n - 3] - b'0'));
            let mm = i64::from((bytes[n - 2] - b'0') * 10 + (bytes[n - 1] - b'0'));
            return Some((sign * (hh * 3600 + mm * 60), &trimmed[..n - 5]));
        }
    }
    None
}

fn parse_naive_core(text: &str) -> Option<NaiveDateTime> {
    let normalized = text.trim().replace(',', ".");
    let formats = [
        "%Y-%m-%dT%H:%M:%S%.f",
        "%Y-%m-%d %H:%M:%S%.f",
        "%Y-%m-%dT%H:%M:%S",
        "%Y-%m-%d %H:%M:%S",
        "%m/%d/%Y %H:%M:%S",
        "%Y-%m-%d",
        "%m/%d/%Y",
    ];
    for fmt in formats {
        if let Ok(dt) = NaiveDateTime::parse_from_str(&normalized, fmt) {
            return Some(dt);
        }
    }
    if let Ok(d) = NaiveDate::parse_from_str(&normalized, "%Y-%m-%d") {
        return d.and_hms_opt(0, 0, 0);
    }
    if let Ok(t) = NaiveTime::parse_from_str(&normalized, "%H:%M:%S") {
        return Some(NaiveDate::from_ymd_opt(1900, 1, 1)?.and_time(t));
    }
    None
}

/// 解析 ISO / 常见日期时间 / 带时区 / Unix 秒/毫秒文本为 UTC naive。
pub fn parse_datetime_text(text: &str) -> Option<NaiveDateTime> {
    let s = text.trim();
    if s.is_empty() {
        return None;
    }
    if s.bytes().all(|b| b.is_ascii_digit()) && (s.len() == 10 || s.len() == 13) {
        return parse_unix_text(s);
    }
    let normalized = s.replace(',', ".");
    if let Ok(dt) = DateTime::parse_from_rfc3339(&normalized) {
        return Some(dt.naive_utc());
    }
    if let Some((offset_secs, base)) = parse_offset(s) {
        if let Some(dt) = parse_naive_core(base) {
            return Some(dt - Duration::seconds(offset_secs));
        }
    }
    if let Ok(dt) = DateTime::parse_from_str(&normalized, "%Y-%m-%dT%H:%M:%S%.f%z") {
        return Some(dt.naive_utc());
    }
    if let Ok(dt) = DateTime::parse_from_str(&normalized, "%Y-%m-%d %H:%M:%S%.f%z") {
        return Some(dt.naive_utc());
    }
    parse_naive_core(s)
}

pub fn parse_unix_text(text: &str) -> Option<NaiveDateTime> {
    let digits = text.trim();
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let raw: i64 = digits.parse().ok()?;
    let (secs, nanos) = if digits.len() >= 12 {
        (raw / 1000, ((raw % 1000) * 1_000_000) as u32)
    } else {
        (raw, 0)
    };
    DateTime::from_timestamp(secs, nanos).map(|dt| dt.naive_utc())
}

/// 将 Python strptime 格式中的 `%z`/`%f` 差异转换为 chrono 可严格解析的格式。
/// 返回 (chrono 格式, 小数分隔符是否需要从逗号替换为点)。
fn translate_python_format(fmt: &str) -> (String, bool) {
    let mut translated = fmt.to_string();
    let mut comma_fraction = false;
    if translated.contains(",%f") {
        translated = translated.replace(",%f", "%.f");
        comma_fraction = true;
    }
    translated = translated.replace(".%f", "%.f");
    // Python `%z` 接受 `Z` 与 +HHMM/+HH:MM；chrono 需 `%#z` 才接受 `Z`。
    // 跳过转义 `%%`，避免把字面量 `%z` 当指令改写。
    let mut out = String::with_capacity(translated.len() + 4);
    let mut chars = translated.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch != '%' {
            out.push(ch);
            continue;
        }
        match chars.peek().copied() {
            Some('%') => {
                out.push_str("%%");
                chars.next();
            }
            Some('z') => {
                out.push_str("%#z");
                chars.next();
            }
            _ => out.push('%'),
        }
    }
    (out, comma_fraction)
}

fn parse_translated_datetime(text: &str, fmt: &str) -> Option<NaiveDateTime> {
    if let Ok(dt) = DateTime::parse_from_str(text, fmt) {
        return Some(dt.naive_utc());
    }
    if let Ok(dt) = NaiveDateTime::parse_from_str(text, fmt) {
        return Some(dt);
    }
    None
}

/// 旧 Python `parse_datetime` 的 `%s`/`unix` 语义：整数走精确路径，
/// 小数/科学计数法按 float 秒解析；大于 1e12 视为毫秒（与旧实现一致）。
fn parse_unix_flexible(text: &str) -> Option<NaiveDateTime> {
    let s = text.trim();
    if s.is_empty() {
        return None;
    }
    if s.bytes().all(|b| b.is_ascii_digit()) {
        return parse_unix_text(s);
    }
    let value: f64 = s.parse().ok()?;
    if !value.is_finite() {
        return None;
    }
    let seconds = if value > 1e12 { value / 1000.0 } else { value };
    let whole = seconds.trunc();
    if whole < i64::MIN as f64 || whole > i64::MAX as f64 {
        return None;
    }
    let mut secs = whole as i64;
    // Python datetime 精度为微秒；从 float 秒换算时按微秒取整，避免二进制浮点误差。
    let mut micros = ((seconds - whole) * 1_000_000.0).round() as i64;
    if micros >= 1_000_000 {
        secs += 1;
        micros -= 1_000_000;
    } else if micros < 0 {
        secs -= 1;
        micros += 1_000_000;
    }
    DateTime::from_timestamp(secs, (micros * 1000) as u32).map(|dt| dt.naive_utc())
}

pub fn parse_with_format(text: &str, format: &str) -> Option<NaiveDateTime> {
    let fmt = format.trim();
    let text = text.trim();
    if fmt.is_empty() || text.is_empty() {
        return None;
    }
    // 与旧 TimeRangeMatcher/strptime 语义一致：自定义格式严格匹配，
    // 不自动追加小数秒/时区候选，也不在格式失败后回退到通用自动解析。
    if fmt == "unix" || fmt == "%s" {
        return parse_unix_flexible(text);
    }
    let (chrono_fmt, comma_fraction) = translate_python_format(fmt);
    if !comma_fraction {
        return parse_translated_datetime(text, &chrono_fmt);
    }
    // Python 格式 `,%f` 只接受逗号小数；转换为 chrono `%.f` 后逐个把候选逗号换成点。
    for (idx, _) in text.match_indices(',') {
        let mut candidate = String::with_capacity(text.len());
        candidate.push_str(&text[..idx]);
        candidate.push('.');
        candidate.push_str(&text[idx + 1..]);
        if let Some(dt) = parse_translated_datetime(&candidate, &chrono_fmt) {
            return Some(dt);
        }
    }
    None
}


fn digit_at(b: &[u8], idx: usize, count: usize) -> Option<u32> {
    if idx + count > b.len() {
        return None;
    }
    let mut value = 0u32;
    for &ch in &b[idx..idx + count] {
        if !ch.is_ascii_digit() {
            return None;
        }
        value = value * 10 + (ch - b'0') as u32;
    }
    Some(value)
}

fn fast_parse_date_time_at(
    line: &str,
    i: usize,
    required_sep: Option<u8>,
    allow_tz: bool,
) -> Option<NaiveDateTime> {
    let b = line.as_bytes();
    if i + 10 > b.len() {
        return None;
    }
    let y = digit_at(b, i, 4)?;
    if b[i + 4] != b'-' || b[i + 7] != b'-' {
        return None;
    }
    let mo = digit_at(b, i + 5, 2)?;
    let d = digit_at(b, i + 8, 2)?;
    let mut pos = i + 10;
    // 日期/时间分隔符：旧实现标准格式正则允许任意空白（`\s+`），ISO 模式仅接受 `T`。
    match required_sep {
        Some(b'T') => {
            if b.get(pos) != Some(&b'T') {
                return None;
            }
            pos += 1;
        }
        Some(b' ') => {
            if !b.get(pos).is_some_and(u8::is_ascii_whitespace) {
                return None;
            }
            while b.get(pos).is_some_and(u8::is_ascii_whitespace) {
                pos += 1;
            }
        }
        None => {
            if b.get(pos) == Some(&b'T') {
                pos += 1;
            } else if b.get(pos).is_some_and(u8::is_ascii_whitespace) {
                while b.get(pos).is_some_and(u8::is_ascii_whitespace) {
                    pos += 1;
                }
            } else {
                return None;
            }
        }
        Some(_) => return None,
    }
    if pos + 8 > b.len() || b[pos + 2] != b':' || b[pos + 5] != b':' {
        return None;
    }
    let h = digit_at(b, pos, 2)?;
    let mi = digit_at(b, pos + 3, 2)?;
    let sec = digit_at(b, pos + 6, 2)?;
    pos += 8;
    let mut nanos = 0u32;
    if pos < b.len() && (b[pos] == b'.' || b[pos] == b',') {
        pos += 1;
        let start = pos;
        let mut scale = 100_000_000u32;
        while pos < b.len() && b[pos].is_ascii_digit() {
            if pos - start < 9 {
                nanos += (b[pos] - b'0') as u32 * scale;
                scale /= 10;
            }
            pos += 1;
        }
        if pos == start {
            return None;
        }
    }
    let date = NaiveDate::from_ymd_opt(y as i32, mo, d)?;
    let time = NaiveTime::from_hms_nano_opt(h, mi, sec, nanos)?;
    let mut dt = date.and_time(time);
    if !allow_tz {
        return Some(dt);
    }
    if pos < b.len() && (b[pos] == b'Z' || b[pos] == b'z') {
        return Some(dt);
    }
    if pos + 5 <= b.len() && (b[pos] == b'+' || b[pos] == b'-') {
        let sign = if b[pos] == b'-' { -1 } else { 1 };
        if pos + 6 <= b.len() && b[pos + 3] == b':' {
            if let (Some(oh), Some(om)) =
                (digit_at(b, pos + 1, 2), digit_at(b, pos + 4, 2))
            {
                dt = dt - Duration::seconds(sign as i64 * (oh as i64 * 3600 + om as i64 * 60));
                return Some(dt);
            }
        } else if let (Some(oh), Some(om)) =
            (digit_at(b, pos + 1, 2), digit_at(b, pos + 3, 2))
        {
            dt = dt - Duration::seconds(sign as i64 * (oh as i64 * 3600 + om as i64 * 60));
            return Some(dt);
        }
    }
    Some(dt)
}

fn fast_parse_us_at(line: &str, i: usize) -> Option<NaiveDateTime> {
    let b = line.as_bytes();
    if i + 10 > b.len() || b[i + 2] != b'/' || b[i + 5] != b'/' {
        return None;
    }
    let mo = digit_at(b, i, 2)?;
    let d = digit_at(b, i + 3, 2)?;
    let y = digit_at(b, i + 6, 4)?;
    let date = NaiveDate::from_ymd_opt(y as i32, mo, d)?;
    let mut pos = i + 10;
    // US 格式同样允许日期与时间之间任意空白（旧正则 `\s+`）。
    if !b.get(pos).is_some_and(u8::is_ascii_whitespace) {
        return None;
    }
    while b.get(pos).is_some_and(u8::is_ascii_whitespace) {
        pos += 1;
    }
    if pos + 8 > b.len() || b[pos + 2] != b':' || b[pos + 5] != b':' {
        return None;
    }
    let h = digit_at(b, pos, 2)?;
    let mi = digit_at(b, pos + 3, 2)?;
    let sec = digit_at(b, pos + 6, 2)?;
    Some(date.and_hms_opt(h, mi, sec)?)
}

fn fast_parse_time_only_at(line: &str, i: usize) -> Option<NaiveDateTime> {
    let b = line.as_bytes();
    if i + 8 > b.len() || b[i + 2] != b':' || b[i + 5] != b':' {
        return None;
    }
    let h = digit_at(b, i, 2)?;
    let mi = digit_at(b, i + 3, 2)?;
    let sec = digit_at(b, i + 6, 2)?;
    Some(NaiveDate::from_ymd_opt(1900, 1, 1)?.and_hms_opt(h, mi, sec)?)
}

/// 仅匹配 ISO 8601（`YYYY-MM-DDTHH:MM:SS[.frac][Z|±HH:MM|±HHMM]`），用于 time_format=iso。
pub fn extract_iso_timestamp_fast(line: &str) -> Option<NaiveDateTime> {
    let b = line.as_bytes();
    let mut i = 0usize;
    while i < b.len() {
        if !b[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let start = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        // 与内置正则的未锚定匹配一致：年份可从较长数字串尾部开始（如 `12024-01-15T...`）。
        if i - start >= 4 && b.get(i) == Some(&b'-') {
            if let Some(dt) = fast_parse_date_time_at(line, i - 4, Some(b'T'), true) {
                return Some(dt);
            }
        }
    }
    None
}

/// 仅匹配标准空格日期时间（`YYYY-MM-DD HH:MM:SS[.frac]`，含逗号毫秒；忽略时区后缀按 naive 处理），
/// 用于 time_format=standard。
pub fn extract_standard_timestamp_fast(line: &str) -> Option<NaiveDateTime> {
    let b = line.as_bytes();
    let mut i = 0usize;
    while i < b.len() {
        if !b[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let start = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        if i - start >= 4 && b.get(i) == Some(&b'-') {
            if let Some(dt) = fast_parse_date_time_at(line, i - 4, Some(b' '), false) {
                return Some(dt);
            }
        }
    }
    None
}

/// 快速扫描行内时间戳（避免逐行正则/多次格式解析）；覆盖内置常见格式。
pub fn extract_auto_timestamp_fast(line: &str) -> Option<NaiveDateTime> {
    let b = line.as_bytes();
    let mut i = 0usize;
    let mut time_only: Option<NaiveDateTime> = None;
    let mut unix_candidate: Option<NaiveDateTime> = None;
    while i < b.len() {
        if !b[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let run_start = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        let run_end = i;
        let run_len = run_end - run_start;
        if run_len == 10 || run_len == 13 {
            let before_ok = run_start == 0 || !b[run_start - 1].is_ascii_digit();
            let after_ok = run_end >= b.len() || !b[run_end].is_ascii_digit();
            if before_ok && after_ok && unix_candidate.is_none() {
                unix_candidate = parse_unix_text(&line[run_start..run_end]);
            }
        }
        // 未锚定匹配：合法日期/时间可从较长数字串尾部开始，避免被前缀数字吞掉后降级为时间-only。
        if run_len >= 4 && b.get(run_end) == Some(&b'-') {
            if let Some(dt) = fast_parse_date_time_at(line, run_end - 4, None, true) {
                return Some(dt);
            }
        }
        if run_len >= 2 && b.get(run_end) == Some(&b'/') {
            if let Some(dt) = fast_parse_us_at(line, run_end - 2) {
                return Some(dt);
            }
        }
        if time_only.is_none() && run_len >= 2 && b.get(run_end) == Some(&b':') {
            if let Some(dt) = fast_parse_time_only_at(line, run_end - 2) {
                time_only = Some(dt);
            }
        }
    }
    time_only.or(unix_candidate)
}

pub fn extract_auto_timestamp(line: &str) -> Option<NaiveDateTime> {
    for pattern in common_patterns() {
        for caps in pattern.captures_iter(line) {
            let Some(m) = caps.get(1) else { continue };
            let text = m.as_str();
            if let Some(dt) = parse_datetime_text(text) {
                return Some(dt);
            }
            if text.bytes().all(|b| b.is_ascii_digit()) {
                if let Some(dt) = parse_unix_text(text) {
                    return Some(dt);
                }
            }
        }
    }
    None
}

pub fn now_utc_naive() -> NaiveDateTime {
    Utc::now().naive_utc()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_common_formats() {
        let base = NaiveDate::from_ymd_opt(2024, 1, 15)
            .unwrap()
            .and_hms_opt(10, 30, 45)
            .unwrap();
        assert_eq!(parse_datetime_text("2024-01-15 10:30:45"), Some(base));
        assert_eq!(parse_datetime_text("2024-01-15T10:30:45"), Some(base));
        assert_eq!(parse_datetime_text("2024-01-15T10:30:45.123Z"), Some(base + Duration::milliseconds(123)));
        assert_eq!(parse_datetime_text("01/15/2024 10:30:45"), Some(base));
        assert_eq!(parse_datetime_text("2024-01-15 10:30:45,123"), Some(base + Duration::milliseconds(123)));
        assert_eq!(parse_datetime_text("10:30:45"), Some(NaiveDate::from_ymd_opt(1900, 1, 1).unwrap().and_hms_opt(10, 30, 45).unwrap()));
        assert_eq!(parse_unix_text("1705314645"), Some(base));
        assert_eq!(parse_unix_text("1705314645123"), Some(base + Duration::milliseconds(123)));
        assert_eq!(parse_datetime_text("2024-01-15T18:30:45+08:00"), Some(base));
    }

    #[test]
    fn parse_with_format_is_strict_without_generic_fallback() {
        let base = NaiveDate::from_ymd_opt(2024, 1, 15)
            .unwrap()
            .and_hms_opt(10, 30, 45)
            .unwrap();
        assert_eq!(
            parse_with_format("2024-01-15 10:30:45", "%Y-%m-%d %H:%M:%S"),
            Some(base)
        );
        assert_eq!(
            parse_with_format("2024-01-15T10:30:45", "%Y-%m-%d %H:%M:%S"),
            None,
            "自定义格式不得接受分隔符不符的 ISO 时间"
        );
        assert_eq!(
            parse_with_format("2024-01-15 10:30:45.500", "%Y-%m-%d %H:%M:%S"),
            None,
            "自定义格式不得自动放宽小数秒"
        );
        assert_eq!(
            parse_with_format("2024-01-15 10:30:45,500", "%Y-%m-%d %H:%M:%S,%f"),
            Some(base + Duration::milliseconds(500)),
            "显式逗号小数格式应保留"
        );
        assert_eq!(
            parse_with_format("2024-01-15T10:30:45Z", "%Y-%m-%dT%H:%M:%S%z"),
            Some(base),
            "显式 %z 格式解析 Z 时区"
        );
    }

    #[test]
    fn parse_with_format_unix_accepts_fractional_seconds() {
        let base = NaiveDate::from_ymd_opt(2024, 1, 15)
            .unwrap()
            .and_hms_opt(10, 30, 45)
            .unwrap();
        assert_eq!(
            parse_with_format("1705314645.123", "unix"),
            Some(base + Duration::milliseconds(123)),
            "自定义 unix 格式应支持小数秒（旧 Python float 语义）"
        );
        assert_eq!(
            parse_with_format("1705314645.5", "%s"),
            Some(base + Duration::milliseconds(500)),
            "%s 格式应支持小数秒"
        );
        assert_eq!(
            parse_with_format("1705314645123.5", "unix"),
            Some(base + Duration::milliseconds(123) + Duration::microseconds(500)),
            "13 位毫秒小数应折算为毫秒+小数微秒"
        );
        assert_eq!(parse_with_format("1705314645123", "unix"), Some(base + Duration::milliseconds(123)));
        assert_eq!(parse_with_format("not-unix", "unix"), None);
    }

    #[test]
    fn non_ascii_text_never_panics_time_parsing() {
        // 尾部固定字节切片必须在其后判断 ASCII 时区标记，否则非 ASCII 字符会触发 UTF-8 边界 panic。
        assert_eq!(parse_datetime_text("中文x"), None);
        assert_eq!(parse_datetime_text("中文"), None);
        assert_eq!(parse_datetime_text("2024-01-15 10:30:45 中文"), None);
        assert_eq!(parse_datetime_text("2024-01-15T10:30:45+08:00 日志"), None);
        assert_eq!(
            parse_with_format("2024-01-15 10:30:45 错误", "%Y-%m-%d %H:%M:%S"),
            None
        );
        // 合法紧凑时区后缀仍按偏移解析。
        let utc = NaiveDate::from_ymd_opt(2024, 1, 15)
            .unwrap()
            .and_hms_opt(2, 30, 45)
            .unwrap();
        assert_eq!(parse_datetime_text("2024-01-15T10:30:45+0800"), Some(utc));
        assert_eq!(parse_datetime_text("2024-01-15T10:30:45+08:00"), Some(utc));
    }

    #[test]
    fn timezone_offsets_match_reference_parser() {
        use crate::time_index::parse_time_for_filter;
        for ts in [
            "2024-01-15T10:00:00+08:00",
            "2024-01-15T10:00:00+0800",
            "2024-01-15T10:00:00-05:00",
            "2024-01-15T10:00:00-0500",
            "2024-01-15T10:00:00Z",
            "2024-01-15 10:00:00+08:00",
            "2024-01-15 10:00:00+0800",
        ] {
            let line = format!("[INFO] {ts} request ok");
            let fast = parse_time_for_filter(&line, "auto");
            let reference = parse_datetime_text(ts);
            assert_eq!(fast, reference, "ts={ts}");
        }
    }

    #[test]
    fn extracts_auto_timestamp_from_log_line() {
        let found = extract_auto_timestamp("2024-01-15 10:30:45 INFO boot").unwrap();
        assert_eq!(found.to_string(), "2024-01-15 10:30:45");
        assert!(extract_auto_timestamp("no timestamp here").is_none());
    }
}

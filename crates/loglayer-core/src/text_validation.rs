//! 严格文本校验、策略转换与受管快照发布（原生 Rust 实现）。
//!
//! 展示路径仍按选定编码解码；本模块是非法日志校验/转换的单一事实源：
//! 完整严格扫描文件，区分合法文本、编码不匹配、可转换的非法文本与二进制，
//! 并在用户确认快照后流式生成严格合法 UTF-8 派生副本（原文件永不修改）。

use crate::encoding::{self, EncodingSpec};
use crate::sha256::Sha256;
use crate::source::{LineIndex, LineIndexBuilder};
use encoding_rs::CoderResult;
use memmap2::MmapOptions;
use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const INSPECTION_SCHEMA_VERSION: u32 = 1;
pub const CONVERSION_SCHEMA_VERSION: u32 = 1;
pub const DEFAULT_POLICY_ID: &str = "replace-invalid-nul-v1";
pub const EXTRACT_STRINGS_POLICY_ID: &str = "extract-printable-strings-v1";
pub const STRINGS_MIN_LENGTH: usize = 4;
pub const REPLACEMENT_CHAR: &str = "\u{FFFD}";
pub const NUL_VISIBLE_CHAR: &str = "\u{2400}";
pub const SAFE_PREVIEW_CHARS: usize = 4096;
const COPY_CHUNK_BYTES: usize = 1024 * 1024;
pub const MAX_CONCURRENT_INSPECTIONS: usize = 2;

/// 允许提交的转换策略：损坏文本替换与二进制可读字符串兜底提取。
pub fn is_supported_conversion_policy(policy_id: &str) -> bool {
    policy_id == DEFAULT_POLICY_ID || policy_id == EXTRACT_STRINGS_POLICY_ID
}

fn strings_extraction_policy() -> ConversionPolicy {
    ConversionPolicy {
        id: EXTRACT_STRINGS_POLICY_ID.into(),
        label: "提取可读字符串（兜底）".into(),
        description: "类似 strings -a：忽略编码，扫描原始字节中连续至少 4 个可打印 ASCII 字符（含空格与 Tab），每条结果单独成行写入严格的 UTF-8 文本；会丢失上下文并可能混入二进制噪声，原文件保持不变。".into(),
        lossy: true,
    }
}

const BINARY_SIGNATURES: &[&[u8]] = &[
    b"\x7fELF",
    b"MZ\x90\x00",
    b"\xfe\xed\xfa\xce",
    b"\xfe\xed\xfa\xcf",
    b"\xce\xfa\xed\xfe",
    b"\xcf\xfa\xed\xfe",
    b"\xca\xfe\xba\xbe",
    b"\x89PNG\r\n\x1a\n",
    b"\xff\xd8\xff",
    b"GIF87a",
    b"GIF89a",
    b"PK\x03\x04",
    b"PK\x05\x06",
    b"PK\x07\x08",
    b"%PDF-",
    b"\x1f\x8b",
    b"BZh",
    b"\xfd7zXZ\x00",
    b"7z\xbc\xaf\x27\x1c",
    b"Rar!\x1a\x07",
    b"SQLite format 3\x00",
];

const ALLOWED_WHITESPACE: &[char] = &['\t', '\n', '\r', '\x0c', '\x1b'];

#[derive(Debug, thiserror::Error)]
pub enum ValidationError {
    #[error("io error: {0}")]
    Io(#[from] io::Error),
    #[error("unsupported encoding: {0}")]
    UnsupportedEncoding(String),
    #[error("cancelled")]
    Cancelled,
}

#[derive(Debug, thiserror::Error)]
pub enum ConversionError {
    #[error("cancelled")]
    Cancelled,
    #[error("{0}")]
    SourceChanged(String),
    #[error("{0}")]
    OutputInvalid(String),
    #[error("io error: {0}")]
    Io(#[from] io::Error),
    #[error("{0}")]
    InvalidInput(String),
}

#[derive(Debug)]
enum ScanError {
    Cancelled,
    Io(io::Error),
}

impl From<io::Error> for ScanError {
    fn from(value: io::Error) -> Self {
        ScanError::Io(value)
    }
}

impl From<ScanError> for ValidationError {
    fn from(value: ScanError) -> Self {
        match value {
            ScanError::Cancelled => ValidationError::Cancelled,
            ScanError::Io(error) => ValidationError::Io(error),
        }
    }
}

impl From<ScanError> for ConversionError {
    fn from(value: ScanError) -> Self {
        match value {
            ScanError::Cancelled => ConversionError::Cancelled,
            ScanError::Io(error) => ConversionError::Io(error),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextFileSnapshot {
    pub path: String,
    pub device: i64,
    pub inode: i64,
    pub size: u64,
    pub mtime_ms: i64,
    pub cutoff_byte: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncodingCandidate {
    pub id: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConversionPolicy {
    pub id: String,
    pub label: String,
    pub description: String,
    pub lossy: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextSample {
    pub byte_offset: u64,
    pub line: u64,
    pub kind: String,
    pub length: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextInspection {
    pub schema_version: u32,
    pub status: String,
    pub encoding: String,
    pub encoding_label: String,
    pub requested_encoding: String,
    pub encoding_source: Option<String>,
    pub invalid_bytes: u64,
    pub nul_count: u64,
    pub max_invalid_span: u64,
    pub samples: Vec<TextSample>,
    pub convertible: bool,
    pub policies: Vec<ConversionPolicy>,
    pub candidate_encodings: Vec<EncodingCandidate>,
    pub recommended_encoding: Option<String>,
    pub alternate_encodings: Vec<String>,
    pub policy_id: Option<String>,
    pub preview: String,
    pub preview_truncated: bool,
    pub snapshot: Option<TextFileSnapshot>,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConversionRecord {
    pub source_path: String,
    pub output_path: String,
    pub record_path: String,
    pub output_file: String,
    pub encoding: String,
    pub policy_id: String,
    pub input_bytes: u64,
    pub output_bytes: u64,
    pub output_sha256: String,
    pub replacements: BTreeMap<String, u64>,
    pub created_at_ms: i64,
    pub snapshot: TextFileSnapshot,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConvertedFromMetadata {
    pub source_path: String,
    pub source_name: String,
    pub encoding: Option<String>,
    pub policy_id: Option<String>,
    pub converted_at: Option<i64>,
    pub source_sha256: Option<String>,
    pub output_sha256: Option<String>,
    pub replacements: BTreeMap<String, u64>,
    pub record_path: String,
}

struct ScanOutcome {
    invalid_bytes: u64,
    nul_count: u64,
    max_invalid_span: u64,
    total_chars: u64,
    control_count: u64,
    samples: Vec<TextSample>,
    preview: String,
    preview_truncated: bool,
    output_bytes: u64,
    output_sha256: Option<String>,
}

struct ScanProcessor<'w, 'c> {
    writer: Option<&'w mut dyn Write>,
    output_hasher: Option<Sha256>,
    cancel: Option<&'c dyn Fn() -> bool>,
    next_cancel_check: u64,
    /// 当前扫描段首字节在完整文件中的绝对偏移（分块流式扫描时由外层设置）。
    offset_base: u64,
    preview: String,
    preview_chars: usize,
    preview_truncated: bool,
    invalid_bytes: u64,
    nul_count: u64,
    max_invalid_span: u64,
    invalid_span_len: u64,
    invalid_span_end: Option<u64>,
    total_chars: u64,
    control_count: u64,
    samples: Vec<TextSample>,
    current_line: u64,
    output_bytes: u64,
    line_index: Option<LineIndexBuilder>,
}

impl<'w, 'c> ScanProcessor<'w, 'c> {
    #[cfg(test)]
    fn new(
        writer: Option<&'w mut dyn Write>,
        cancel: Option<&'c dyn Fn() -> bool>,
    ) -> Self {
        Self::new_with_line_index(writer, cancel, None)
    }

    fn new_with_line_index(
        writer: Option<&'w mut dyn Write>,
        cancel: Option<&'c dyn Fn() -> bool>,
        line_index: Option<LineIndexBuilder>,
    ) -> Self {
        let output_hasher = writer.as_ref().map(|_| Sha256::new());
        Self {
            writer,
            output_hasher,
            cancel,
            next_cancel_check: 0,
            offset_base: 0,
            preview: String::new(),
            preview_chars: 0,
            preview_truncated: false,
            invalid_bytes: 0,
            nul_count: 0,
            max_invalid_span: 0,
            invalid_span_len: 0,
            invalid_span_end: None,
            total_chars: 0,
            control_count: 0,
            samples: Vec::new(),
            current_line: 1,
            output_bytes: 0,
            line_index,
        }
    }

    fn maybe_cancel(&mut self, pos: usize) -> Result<(), ScanError> {
        if self.cancel.is_none() {
            return Ok(());
        }
        let absolute = self.offset_base.saturating_add(pos as u64);
        if absolute >= self.next_cancel_check {
            self.next_cancel_check = absolute + 65536;
            if let Some(check) = self.cancel {
                if check() {
                    return Err(ScanError::Cancelled);
                }
            }
        }
        Ok(())
    }

    fn check_cancel(&self) -> Result<(), ScanError> {
        if let Some(check) = self.cancel {
            if check() {
                return Err(ScanError::Cancelled);
            }
        }
        Ok(())
    }

    fn emit_output(&mut self, text: &str) -> Result<(), ScanError> {
        if let Some(hasher) = self.output_hasher.as_mut() {
            hasher.update(text.as_bytes());
        }
        let bytes = text.as_bytes();
        self.output_bytes += bytes.len() as u64;
        if let Some(writer) = self.writer.as_deref_mut() {
            writer.write_all(bytes)?;
        }
        Ok(())
    }

    fn push_preview(&mut self, text: &str) {
        if self.preview_chars >= SAFE_PREVIEW_CHARS {
            if !text.is_empty() {
                self.preview_truncated = true;
            }
            return;
        }
        let remaining = SAFE_PREVIEW_CHARS - self.preview_chars;
        if text.is_ascii() {
            if text.len() <= remaining {
                self.preview.push_str(text);
                self.preview_chars += text.len();
            } else {
                let prefix = &text[..remaining];
                self.preview.push_str(prefix);
                self.preview_chars = SAFE_PREVIEW_CHARS;
                self.preview_truncated = true;
            }
            return;
        }
        let mut count = 0usize;
        let mut end = text.len();
        for (idx, _) in text.char_indices() {
            if count == remaining {
                end = idx;
                self.preview_truncated = true;
                break;
            }
            count += 1;
        }
        self.preview.push_str(&text[..end]);
        self.preview_chars += count;
        if self.preview_chars >= SAFE_PREVIEW_CHARS {
            self.preview_truncated = true;
        }
    }

    fn apply_ascii_plain(&mut self, bytes: &[u8], newlines: u64, controls: u64) {
        self.invalid_span_len = 0;
        self.invalid_span_end = None;
        self.total_chars += bytes.len() as u64;
        self.control_count += controls;
        self.current_line += newlines;
        self.output_bytes += bytes.len() as u64;
        if self.preview_chars >= SAFE_PREVIEW_CHARS {
            if !bytes.is_empty() {
                self.preview_truncated = true;
            }
        } else if let Ok(text) = std::str::from_utf8(bytes) {
            self.push_preview(text);
        }
    }

    fn emit_text(&mut self, text: &str) -> Result<(), ScanError> {
        self.emit_text_at(text, None)
    }

    fn emit_text_at(&mut self, text: &str, raw_base: Option<u64>) -> Result<(), ScanError> {
        if text.is_empty() {
            return Ok(());
        }
        // 合法文本打断连续非法字节跨度统计。
        self.invalid_span_len = 0;
        self.invalid_span_end = None;
        if text.is_ascii() {
            let mut newlines = 0u64;
            for rel in memchr::memchr_iter(b'\n', text.as_bytes()) {
                newlines += 1;
                if let (Some(base), Some(builder)) = (raw_base, self.line_index.as_mut()) {
                    builder.on_newline(base + rel as u64);
                }
            }
            let controls = text
                .as_bytes()
                .iter()
                .filter(|&&byte| {
                    byte < 0x20
                        && byte != 0
                        && !matches!(byte, b'\t' | b'\n' | b'\r' | 0x0c | 0x1b)
                })
                .count() as u64;
            self.total_chars += text.len() as u64;
            self.control_count += controls;
            self.current_line += newlines;
        } else {
            let mut newlines = 0u64;
            let mut controls = 0u64;
            let mut chars = 0u64;
            for (idx, ch) in text.char_indices() {
                chars += 1;
                if ch == '\n' {
                    newlines += 1;
                    if let (Some(base), Some(builder)) = (raw_base, self.line_index.as_mut()) {
                        builder.on_newline(base + idx as u64);
                    }
                }
                let code = ch as u32;
                if code < 0x20 && ch != '\0' && !ALLOWED_WHITESPACE.contains(&ch) {
                    controls += 1;
                }
            }
            self.total_chars += chars;
            self.control_count += controls;
            self.current_line += newlines;
        }
        self.push_preview(text);
        self.emit_output(text)
    }

    fn emit_invalid(&mut self, offset: u64, count: u64) -> Result<(), ScanError> {
        if count == 0 {
            return Ok(());
        }
        self.invalid_bytes += count;
        // 相邻（上一段结束偏移 == 当前起点）的非法字节序列累计为连续跨度。
        let span = if self.invalid_span_end == Some(offset) {
            self.invalid_span_len.saturating_add(count)
        } else {
            count
        };
        self.invalid_span_len = span;
        self.invalid_span_end = Some(offset.saturating_add(count));
        if span > self.max_invalid_span {
            self.max_invalid_span = span;
        }
        if self.samples.len() < 12 {
            self.samples.push(TextSample {
                byte_offset: offset,
                line: self.current_line,
                kind: "invalid_byte".into(),
                length: count,
            });
        }
        self.total_chars += count;
        let replacement = REPLACEMENT_CHAR.repeat(count as usize);
        self.push_preview(&replacement);
        self.emit_output(&replacement)
    }

    fn emit_nul(&mut self, offset: u64) -> Result<(), ScanError> {
        self.invalid_span_len = 0;
        self.invalid_span_end = None;
        self.nul_count += 1;
        if self.samples.len() < 12 {
            self.samples.push(TextSample {
                byte_offset: offset,
                line: self.current_line,
                kind: "nul".into(),
                length: 1,
            });
        }
        self.total_chars += 1;
        self.push_preview(NUL_VISIBLE_CHAR);
        self.emit_output(NUL_VISIBLE_CHAR)
    }

    fn finish_with_index(mut self) -> (ScanOutcome, Option<LineIndexBuilder>) {
        let output_sha256 = self.output_hasher.take().map(|hasher| hasher.finalize_hex());
        let line_index = self.line_index.take();
        (
            ScanOutcome {
                invalid_bytes: self.invalid_bytes,
                nul_count: self.nul_count,
                max_invalid_span: self.max_invalid_span,
                total_chars: self.total_chars,
                control_count: self.control_count,
                samples: self.samples,
                preview: self.preview,
                preview_truncated: self.preview_truncated,
                output_bytes: self.output_bytes,
                output_sha256,
            },
            line_index,
        )
    }

    #[cfg(test)]
    fn finish(self) -> ScanOutcome {
        self.finish_with_index().0
    }
}

fn flush_utf8_run(
    data: &[u8],
    start: usize,
    end: usize,
    processor: &mut ScanProcessor<'_, '_>,
) -> Result<(), ScanError> {
    if start < end {
        let text = std::str::from_utf8(&data[start..end])
            .map_err(|error| ScanError::Io(io::Error::new(io::ErrorKind::InvalidData, error)))?;
        processor.emit_text(text)?;
    }
    Ok(())
}

fn valid_utf8_sequence_len(data: &[u8], index: usize) -> Option<usize> {
    let byte = data[index];
    let len = if (0xC2..=0xDF).contains(&byte) {
        2
    } else if (0xE0..=0xEF).contains(&byte) {
        3
    } else if (0xF0..=0xF4).contains(&byte) {
        4
    } else {
        return None;
    };
    if index + len > data.len() {
        return None;
    }
    if !data[index + 1..index + len]
        .iter()
        .all(|byte| (0x80..=0xBF).contains(byte))
    {
        return None;
    }
    std::str::from_utf8(&data[index..index + len])
        .ok()
        .map(|_| len)
}

#[derive(Clone, Copy, Debug)]
struct AsciiPlainStats {
    newlines: u64,
    controls: u64,
}

trait AsciiLineSink {
    fn newline_mask(&mut self, abs: usize, mask: u32);
    fn newline_byte(&mut self, break_pos: usize);
}

struct NoopAsciiLineSink;

impl AsciiLineSink for NoopAsciiLineSink {
    #[inline(always)]
    fn newline_mask(&mut self, _abs: usize, _mask: u32) {}
    #[inline(always)]
    fn newline_byte(&mut self, _break_pos: usize) {}
}

struct BuilderAsciiLineSink<'a> {
    builder: &'a mut LineIndexBuilder,
}

impl<'a> AsciiLineSink for BuilderAsciiLineSink<'a> {
    fn newline_mask(&mut self, abs: usize, mask: u32) {
        self.builder.on_newline_mask(abs as u64, mask);
    }

    fn newline_byte(&mut self, break_pos: usize) {
        self.builder.on_newline(break_pos as u64);
    }
}

/// 仅接受“全部为 ASCII 且不含 NUL”的字节段，一趟向量化统计换行与非允许控制字符。
/// 返回 None 时回退通用 UTF-8 容错路径（负字节/NUL/非法序列按原语义处理）。
#[cfg(target_arch = "x86_64")]
fn scan_ascii_plain_fast_with_sink<S: AsciiLineSink>(
    bytes: &[u8],
    base_abs: usize,
    sink: &mut S,
) -> Option<AsciiPlainStats> {
    use std::arch::x86_64::*;
    let len = bytes.len();
    let mut offset = 0usize;
    let mut newlines = 0u64;
    let mut controls = 0u64;
    unsafe {
        let zero = _mm_setzero_si128();
        let lt20 = _mm_set1_epi8(0x20);
        let nl = _mm_set1_epi8(0x0a);
        let tab = _mm_set1_epi8(0x09);
        let ff = _mm_set1_epi8(0x0c);
        let cr = _mm_set1_epi8(0x0d);
        let esc = _mm_set1_epi8(0x1b);
        while offset + 16 <= len {
            let v = _mm_loadu_si128(bytes.as_ptr().add(offset) as *const __m128i);
            // 高位（非 ASCII）或 NUL 任一出现即交给通用路径。
            if _mm_movemask_epi8(v) != 0
                || _mm_movemask_epi8(_mm_cmpeq_epi8(v, zero)) != 0
            {
                return None;
            }
            let nl_mask = _mm_movemask_epi8(_mm_cmpeq_epi8(v, nl)) as u32;
            sink.newline_mask(base_abs + offset, nl_mask);
            newlines += nl_mask.count_ones() as u64;
            let below = _mm_cmplt_epi8(v, lt20);
            let allowed = _mm_or_si128(
                _mm_cmpeq_epi8(v, tab),
                _mm_or_si128(
                    _mm_cmpeq_epi8(v, nl),
                    _mm_or_si128(
                        _mm_cmpeq_epi8(v, ff),
                        _mm_or_si128(_mm_cmpeq_epi8(v, cr), _mm_cmpeq_epi8(v, esc)),
                    ),
                ),
            );
            let ctrl = _mm_andnot_si128(allowed, below);
            controls += (_mm_movemask_epi8(ctrl) as u32).count_ones() as u64;
            offset += 16;
        }
    }
    for (tail_index, &byte) in bytes[offset..].iter().enumerate() {
        if byte == 0 || byte >= 0x80 {
            return None;
        }
        if byte == b'\n' {
            newlines += 1;
            sink.newline_byte(base_abs + offset + tail_index);
        }
        if byte < 0x20 && !matches!(byte, b'\t' | b'\n' | b'\r' | 0x0c | 0x1b) {
            controls += 1;
        }
    }
    Some(AsciiPlainStats {
        newlines,
        controls,
    })
}

#[cfg(not(target_arch = "x86_64"))]
fn scan_ascii_plain_fast_with_sink<S: AsciiLineSink>(
    bytes: &[u8],
    base_abs: usize,
    sink: &mut S,
) -> Option<AsciiPlainStats> {
    let mut newlines = 0u64;
    let mut controls = 0u64;
    for (index, &byte) in bytes.iter().enumerate() {
        if byte == 0 || byte >= 0x80 {
            return None;
        }
        if byte == b'\n' {
            newlines += 1;
            sink.newline_byte(base_abs + index);
        }
        if byte < 0x20 && !matches!(byte, b'\t' | b'\n' | b'\r' | 0x0c | 0x1b) {
            controls += 1;
        }
    }
    Some(AsciiPlainStats {
        newlines,
        controls,
    })
}

fn scan_ascii_plain_fast(bytes: &[u8]) -> Option<AsciiPlainStats> {
    let mut sink = NoopAsciiLineSink;
    scan_ascii_plain_fast_with_sink(bytes, 0, &mut sink)
}

fn scan_utf8_body(data: &[u8], processor: &mut ScanProcessor<'_, '_>) -> Result<(), ScanError> {
    let base = processor.offset_base;
    let len = data.len();
    let mut index = 0usize;
    // 校验/检查路径（无输出 writer、无输出哈希）：纯 ASCII 无 NUL 大段单趟 SIMD 统计。
    if index < len && processor.writer.is_none() && processor.output_hasher.is_none() {
        let base_abs = (processor.offset_base as usize).saturating_add(index);
        let fast = if processor.line_index.is_some() {
            let snapshot = processor.line_index.as_ref().unwrap().state_snapshot();
            let stats = {
                let builder = processor.line_index.as_mut().unwrap();
                let mut sink = BuilderAsciiLineSink { builder };
                scan_ascii_plain_fast_with_sink(&data[index..], base_abs, &mut sink)
            };
            if stats.is_none() {
                processor.line_index.as_mut().unwrap().restore_state(snapshot);
            }
            stats
        } else {
            scan_ascii_plain_fast(&data[index..])
        };
        if let Some(stats) = fast {
            processor.maybe_cancel(index)?;
            processor.apply_ascii_plain(&data[index..], stats.newlines, stats.controls);
            return Ok(());
        }
    }
    // 常见合法 UTF-8（大日志快路径）：无 NUL 且整段严格合法时一次 SIMD 校验 + 单次统计。
    if index < len && memchr::memchr(0, &data[index..]).is_none() {
        match std::str::from_utf8(&data[index..]) {
            Ok(text) => {
                processor.maybe_cancel(index)?;
                let raw_base = if processor.line_index.is_some() {
                    Some(processor.offset_base + index as u64)
                } else {
                    None
                };
                processor.emit_text_at(text, raw_base)?;
                return Ok(());
            }
            Err(error) => {
                let valid_end = error.valid_up_to();
                if valid_end > 0 {
                    if let Ok(text) = std::str::from_utf8(&data[index..index + valid_end]) {
                        processor.emit_text(text)?;
                    }
                }
                index += valid_end;
                if valid_end < len {
                    // 截断/非法序列交给逐字节容错路径统计定位。
                    processor.maybe_cancel(index)?;
                    processor.emit_invalid(base + index as u64, 1)?;
                    index += 1;
                } else {
                    return Ok(());
                }
            }
        }
    }
    let mut run_start = index;
    while index < len {
        processor.maybe_cancel(index)?;
        let byte = data[index];
        if byte == 0 {
            flush_utf8_run(data, run_start, index, processor)?;
            processor.emit_nul(base + index as u64)?;
            index += 1;
            run_start = index;
            continue;
        }
        if byte < 0x80 {
            index += 1;
            continue;
        }
        match valid_utf8_sequence_len(data, index) {
            Some(seq_len) => index += seq_len,
            None => {
                flush_utf8_run(data, run_start, index, processor)?;
                processor.emit_invalid(base + index as u64, 1)?;
                index += 1;
                run_start = index;
            }
        }
    }
    flush_utf8_run(data, run_start, index, processor)
}

#[cfg(test)]
fn scan_utf8(data: &[u8], processor: &mut ScanProcessor<'_, '_>) -> Result<(), ScanError> {
    let bom_len = if data.starts_with(&[0xEF, 0xBB, 0xBF]) {
        3
    } else {
        0
    };
    processor.offset_base += bom_len as u64;
    let result = scan_utf8_body(&data[bom_len..], processor);
    processor.offset_base -= bom_len as u64;
    result
}

fn flush_string_buffer(
    buffer: &mut String,
    processor: &mut ScanProcessor<'_, '_>,
) -> Result<(), ScanError> {
    if !buffer.is_empty() {
        processor.emit_text(buffer)?;
        buffer.clear();
    }
    Ok(())
}

fn scan_utf16_body(
    data: &[u8],
    little_endian: bool,
    processor: &mut ScanProcessor<'_, '_>,
) -> Result<(), ScanError> {
    let base = processor.offset_base;
    let len = data.len();
    let mut index = 0usize;
    let mut buffer = String::new();
    while index + 1 < len {
        processor.maybe_cancel(index)?;
        let unit = if little_endian {
            u16::from_le_bytes([data[index], data[index + 1]])
        } else {
            u16::from_be_bytes([data[index], data[index + 1]])
        };
        if unit == 0 {
            flush_string_buffer(&mut buffer, processor)?;
            processor.emit_nul(base + index as u64)?;
            index += 2;
            continue;
        }
        if (0xD800..=0xDBFF).contains(&unit) {
            if index + 4 <= len {
                let next = if little_endian {
                    u16::from_le_bytes([data[index + 2], data[index + 3]])
                } else {
                    u16::from_be_bytes([data[index + 2], data[index + 3]])
                };
                if (0xDC00..=0xDFFF).contains(&next) {
                    let code = 0x10000
                        + (((unit as u32) - 0xD800) << 10)
                        + ((next as u32) - 0xDC00);
                    if let Some(ch) = char::from_u32(code) {
                        buffer.push(ch);
                    }
                    index += 4;
                    if buffer.len() >= 32768 {
                        flush_string_buffer(&mut buffer, processor)?;
                    }
                    continue;
                }
            }
            flush_string_buffer(&mut buffer, processor)?;
            processor.emit_invalid(base + index as u64, 2)?;
            index += 2;
            continue;
        }
        if (0xDC00..=0xDFFF).contains(&unit) {
            flush_string_buffer(&mut buffer, processor)?;
            processor.emit_invalid(base + index as u64, 2)?;
            index += 2;
            continue;
        }
        if let Some(ch) = char::from_u32(unit as u32) {
            buffer.push(ch);
        }
        index += 2;
        if buffer.len() >= 32768 {
            flush_string_buffer(&mut buffer, processor)?;
        }
    }
    flush_string_buffer(&mut buffer, processor)?;
    if index < len {
        processor.emit_invalid(base + index as u64, (len - index) as u64)?;
    }
    Ok(())
}

#[cfg(test)]
fn scan_utf16(
    data: &[u8],
    little_endian: bool,
    processor: &mut ScanProcessor<'_, '_>,
) -> Result<(), ScanError> {
    let bom: &[u8] = if little_endian { b"\xFF\xFE" } else { b"\xFE\xFF" };
    let bom_len = if data.starts_with(bom) { 2 } else { 0 };
    processor.offset_base += bom_len as u64;
    let result = scan_utf16_body(&data[bom_len..], little_endian, processor);
    processor.offset_base -= bom_len as u64;
    result
}

fn single_byte_table(encoding_id: &str) -> Vec<char> {
    let encoding = encoding::encoding_rs_for(encoding_id);
    (0..=255u8)
        .map(|byte| {
            let bytes = [byte];
            let decoded = encoding.decode_without_bom_handling(&bytes).0;
            decoded.chars().next().unwrap_or('\u{FFFD}')
        })
        .collect()
}

fn feed_single_byte_segment(
    table: &[char],
    data: &[u8],
    base: u64,
    processor: &mut ScanProcessor<'_, '_>,
) -> Result<(), ScanError> {
    let mut buffer = String::new();
    for (index, &byte) in data.iter().enumerate() {
        processor.maybe_cancel(index)?;
        if byte == 0 {
            flush_string_buffer(&mut buffer, processor)?;
            processor.emit_nul(base + index as u64)?;
            continue;
        }
        buffer.push(table[byte as usize]);
        if buffer.len() >= 32768 {
            flush_string_buffer(&mut buffer, processor)?;
        }
    }
    flush_string_buffer(&mut buffer, processor)
}

#[cfg(test)]
fn scan_single_byte(
    data: &[u8],
    encoding_id: &str,
    processor: &mut ScanProcessor<'_, '_>,
) -> Result<(), ScanError> {
    let table = single_byte_table(encoding_id);
    let base = processor.offset_base;
    feed_single_byte_segment(&table, data, base, processor)
}

fn process_cjk_output(
    text: &str,
    base_offset: u64,
    processor: &mut ScanProcessor<'_, '_>,
) -> Result<(), ScanError> {
    let mut normal_start = 0usize;
    for (index, ch) in text.char_indices() {
        if ch == '\0' {
            if normal_start < index {
                processor.emit_text(&text[normal_start..index])?;
            }
            processor.emit_nul(base_offset + index as u64)?;
            normal_start = index + ch.len_utf8();
        } else if ch == '\u{FFFD}' {
            if normal_start < index {
                processor.emit_text(&text[normal_start..index])?;
            }
            processor.emit_invalid(base_offset + index as u64, 1)?;
            normal_start = index + ch.len_utf8();
        }
    }
    if normal_start < text.len() {
        processor.emit_text(&text[normal_start..])?;
    }
    Ok(())
}

#[cfg(test)]
fn scan_cjk(
    data: &[u8],
    encoding_id: &str,
    processor: &mut ScanProcessor<'_, '_>,
) -> Result<(), ScanError> {
    let encoding = encoding::encoding_rs_for(encoding_id);
    let mut decoder = encoding.new_decoder_without_bom_handling();
    let chunk_size = 65536usize;
    let mut output = String::with_capacity(chunk_size * 5 + 64);
    let mut pos = 0usize;
    let len = data.len();
    while pos < len {
        processor.maybe_cancel(pos)?;
        let end = (pos + chunk_size).min(len);
        let last = end == len;
        output.clear();
        let (result, read, _replaced) = decoder.decode_to_string(&data[pos..end], &mut output, last);
        process_cjk_output(&output, pos as u64, processor)?;
        pos += read;
        if read == 0 {
            if last {
                break;
            }
            // 防御：输出容量不足时扩大容量重试，避免死循环。
            if matches!(result, CoderResult::OutputFull) {
                output.reserve(chunk_size * 4);
                continue;
            }
            break;
        }
        if last && matches!(result, CoderResult::InputEmpty) {
            break;
        }
    }
    Ok(())
}

#[cfg(test)]
fn scan_with_encoding<'w>(
    data: &[u8],
    encoding_id: &str,
    cancel: Option<&dyn Fn() -> bool>,
    writer: Option<&'w mut dyn Write>,
) -> Result<ScanOutcome, ScanError> {
    let id = encoding::normalize_encoding(encoding_id).unwrap_or("utf-8");
    let mut processor = ScanProcessor::new(writer, cancel);
    processor.check_cancel()?;
    match id {
        "utf-8" => scan_utf8(data, &mut processor)?,
        "utf-16-le" => scan_utf16(data, true, &mut processor)?,
        "utf-16-be" => scan_utf16(data, false, &mut processor)?,
        "windows-1252" | "windows-1251" => {
            scan_single_byte(data, id, &mut processor)?
        }
        _ => scan_cjk(data, id, &mut processor)?,
    }
    Ok(processor.finish())
}

// ===== 分块流式扫描：校验/检查/转换的堆内存不随文件大小线性增长 =====

/// 流式读取固定块大小（1 MiB）；跨块多字节/代理对由各编码状态机保留少量 pending 字节。
const STREAM_CHUNK_BYTES: usize = 1024 * 1024;
const CJK_DECODE_CHUNK_BYTES: usize = 65536;

enum StreamKind {
    Utf8 {
        started: bool,
        head: Vec<u8>,
        pending: Vec<u8>,
        next_abs: u64,
    },
    Utf16 {
        little_endian: bool,
        started: bool,
        head: Vec<u8>,
        pending: Vec<u8>,
        next_abs: u64,
    },
    SingleByte {
        table: Vec<char>,
        next_abs: u64,
    },
    Cjk {
        decoder: encoding_rs::Decoder,
        output: String,
        input_offset: u64,
    },
}

struct StreamScanner<'w, 'c> {
    processor: ScanProcessor<'w, 'c>,
    kind: StreamKind,
}

/// 返回缓冲区末尾“可能是合法多字节序列未完成前缀”的字节数（0..=3）。
fn utf8_incomplete_tail_len(buf: &[u8]) -> usize {
    let len = buf.len();
    if len == 0 {
        return 0;
    }
    let start = len.saturating_sub(3);
    for i in (start..len).rev() {
        let byte = buf[i];
        let need = if (0xC2..=0xDF).contains(&byte) {
            2
        } else if (0xE0..=0xEF).contains(&byte) {
            3
        } else if (0xF0..=0xF4).contains(&byte) {
            4
        } else {
            continue;
        };
        let have = len - i;
        if have < need && buf[i + 1..].iter().all(|b| (0x80..=0xBF).contains(b)) {
            return have;
        }
        return 0;
    }
    0
}

fn feed_utf8_data(
    processor: &mut ScanProcessor<'_, '_>,
    pending: &mut Vec<u8>,
    next_abs: &mut u64,
    data: &[u8],
    last: bool,
) -> Result<(), ScanError> {
    if !pending.is_empty() {
        let mut combined = Vec::with_capacity(pending.len() + data.len());
        combined.extend_from_slice(pending);
        combined.extend_from_slice(data);
        pending.clear();
        return feed_utf8_data(processor, pending, next_abs, &combined, last);
    }
    if data.is_empty() {
        return Ok(());
    }
    let end = if last {
        data.len()
    } else {
        data.len() - utf8_incomplete_tail_len(data)
    };
    let base = *next_abs;
    processor.offset_base = base;
    scan_utf8_body(&data[..end], processor)?;
    pending.clear();
    pending.extend_from_slice(&data[end..]);
    *next_abs = base + end as u64;
    Ok(())
}

fn feed_utf8(
    processor: &mut ScanProcessor<'_, '_>,
    started: &mut bool,
    head: &mut Vec<u8>,
    pending: &mut Vec<u8>,
    next_abs: &mut u64,
    chunk: &[u8],
    last: bool,
) -> Result<(), ScanError> {
    if !*started {
        head.extend_from_slice(chunk);
        if head.len() < 3 && !last {
            return Ok(());
        }
        let skip = if head.starts_with(&[0xEF, 0xBB, 0xBF]) { 3 } else { 0 };
        let data = std::mem::take(head);
        *started = true;
        *next_abs = skip as u64;
        return feed_utf8_data(processor, pending, next_abs, &data[skip..], last);
    }
    feed_utf8_data(processor, pending, next_abs, chunk, last)
}

fn feed_utf16_data(
    processor: &mut ScanProcessor<'_, '_>,
    little_endian: bool,
    pending: &mut Vec<u8>,
    next_abs: &mut u64,
    data: &[u8],
    last: bool,
) -> Result<(), ScanError> {
    if !pending.is_empty() {
        let mut combined = Vec::with_capacity(pending.len() + data.len());
        combined.extend_from_slice(pending);
        combined.extend_from_slice(data);
        pending.clear();
        return feed_utf16_data(
            processor,
            little_endian,
            pending,
            next_abs,
            &combined,
            last,
        );
    }
    if data.is_empty() {
        return Ok(());
    }
    let end = if last {
        data.len()
    } else {
        let mut end = data.len();
        if end % 2 == 1 {
            end -= 1;
        }
        if end >= 2 {
            let unit = if little_endian {
                u16::from_le_bytes([data[end - 2], data[end - 1]])
            } else {
                u16::from_be_bytes([data[end - 2], data[end - 1]])
            };
            if (0xD800..=0xDBFF).contains(&unit) {
                end -= 2;
            }
        }
        end
    };
    let base = *next_abs;
    processor.offset_base = base;
    scan_utf16_body(&data[..end], little_endian, processor)?;
    pending.clear();
    pending.extend_from_slice(&data[end..]);
    *next_abs = base + end as u64;
    Ok(())
}

fn feed_utf16(
    processor: &mut ScanProcessor<'_, '_>,
    little_endian: bool,
    started: &mut bool,
    head: &mut Vec<u8>,
    pending: &mut Vec<u8>,
    next_abs: &mut u64,
    chunk: &[u8],
    last: bool,
) -> Result<(), ScanError> {
    if !*started {
        head.extend_from_slice(chunk);
        if head.len() < 2 && !last {
            return Ok(());
        }
        let bom: &[u8] = if little_endian { b"\xFF\xFE" } else { b"\xFE\xFF" };
        let skip = if head.starts_with(bom) { 2 } else { 0 };
        let data = std::mem::take(head);
        *started = true;
        *next_abs = skip as u64;
        return feed_utf16_data(
            processor,
            little_endian,
            pending,
            next_abs,
            &data[skip..],
            last,
        );
    }
    feed_utf16_data(processor, little_endian, pending, next_abs, chunk, last)
}

fn feed_cjk(
    processor: &mut ScanProcessor<'_, '_>,
    decoder: &mut encoding_rs::Decoder,
    output: &mut String,
    input_offset: &mut u64,
    chunk: &[u8],
    last: bool,
) -> Result<(), ScanError> {
    let mut pos = 0usize;
    while pos < chunk.len() || last {
        let end = (pos + CJK_DECODE_CHUNK_BYTES).min(chunk.len());
        let slice_last = last && end == chunk.len();
        let mut slice = &chunk[pos..end];
        loop {
            processor.check_cancel()?;
            output.clear();
            let (result, read, _) = decoder.decode_to_string(slice, output, slice_last);
            if !output.is_empty() {
                process_cjk_output(output, *input_offset, processor)?;
            }
            *input_offset += read as u64;
            pos += read;
            slice = &slice[read..];
            match result {
                CoderResult::OutputFull => {
                    output.reserve(CJK_DECODE_CHUNK_BYTES * 4);
                    continue;
                }
                CoderResult::InputEmpty => break,
            }
        }
        if last && end == chunk.len() {
            break;
        }
        if pos >= chunk.len() {
            break;
        }
    }
    Ok(())
}

impl<'w, 'c> StreamScanner<'w, 'c> {
    fn new(
        encoding_id: &str,
        writer: Option<&'w mut dyn Write>,
        cancel: Option<&'c dyn Fn() -> bool>,
    ) -> Result<Self, ScanError> {
        Self::new_with_line_index(encoding_id, writer, cancel, None)
    }

    fn new_with_line_index(
        encoding_id: &str,
        writer: Option<&'w mut dyn Write>,
        cancel: Option<&'c dyn Fn() -> bool>,
        line_index: Option<LineIndexBuilder>,
    ) -> Result<Self, ScanError> {
        let id = encoding::normalize_encoding(encoding_id).unwrap_or("utf-8");
        let processor = ScanProcessor::new_with_line_index(writer, cancel, line_index);
        processor.check_cancel()?;
        let kind = match id {
            "utf-8" => StreamKind::Utf8 {
                started: false,
                head: Vec::new(),
                pending: Vec::new(),
                next_abs: 0,
            },
            "utf-16-le" | "utf-16-be" => StreamKind::Utf16 {
                little_endian: id == "utf-16-le",
                started: false,
                head: Vec::new(),
                pending: Vec::new(),
                next_abs: 0,
            },
            "windows-1252" | "windows-1251" => StreamKind::SingleByte {
                table: single_byte_table(id),
                next_abs: 0,
            },
            _ => {
                let encoding = encoding::encoding_rs_for(id);
                StreamKind::Cjk {
                    decoder: encoding.new_decoder_without_bom_handling(),
                    output: String::with_capacity(CJK_DECODE_CHUNK_BYTES * 5 + 64),
                    input_offset: 0,
                }
            }
        };
        Ok(Self { processor, kind })
    }

    fn feed(&mut self, chunk: &[u8], last: bool) -> Result<(), ScanError> {
        let Self { processor, kind } = self;
        processor.check_cancel()?;
        match kind {
            StreamKind::Utf8 {
                started,
                head,
                pending,
                next_abs,
            } => feed_utf8(processor, started, head, pending, next_abs, chunk, last),
            StreamKind::Utf16 {
                little_endian,
                started,
                head,
                pending,
                next_abs,
            } => feed_utf16(
                processor,
                *little_endian,
                started,
                head,
                pending,
                next_abs,
                chunk,
                last,
            ),
            StreamKind::SingleByte { table, next_abs } => {
                let base = *next_abs;
                if !chunk.is_empty() {
                    feed_single_byte_segment(table, chunk, base, processor)?;
                    *next_abs = base + chunk.len() as u64;
                }
                Ok(())
            }
            StreamKind::Cjk {
                decoder,
                output,
                input_offset,
            } => feed_cjk(processor, decoder, output, input_offset, chunk, last),
        }
    }

    fn finish(self) -> Result<ScanOutcome, ScanError> {
        let (outcome, _) = self.finish_with_line_index()?;
        Ok(outcome)
    }

    fn finish_with_line_index(
        mut self,
    ) -> Result<(ScanOutcome, Option<LineIndexBuilder>), ScanError> {
        {
            let Self { processor, kind } = &mut self;
            match kind {
                StreamKind::Utf8 {
                    started,
                    head,
                    pending,
                    next_abs,
                } => feed_utf8(processor, started, head, pending, next_abs, &[], true)?,
                StreamKind::Utf16 {
                    little_endian,
                    started,
                    head,
                    pending,
                    next_abs,
                } => feed_utf16(
                    processor,
                    *little_endian,
                    started,
                    head,
                    pending,
                    next_abs,
                    &[],
                    true,
                )?,
                StreamKind::SingleByte { .. } => {}
                StreamKind::Cjk {
                    decoder,
                    output,
                    input_offset,
                } => feed_cjk(processor, decoder, output, input_offset, &[], true)?,
            }
            processor.check_cancel()?;
        }
        let Self { processor, .. } = self;
        Ok(processor.finish_with_index())
    }
}

struct StringsOutcome {
    output_bytes: u64,
    output_sha256: Option<String>,
    extracted_strings: u64,
}

fn is_string_byte(byte: u8) -> bool {
    matches!(byte, 0x20..=0x7E | b'\t')
}

/// 类似 `strings -a` 的有界流式提取器：忽略编码，提取连续至少 4 个可打印 ASCII 字节并逐行输出。
struct StringsExtractor<'w, 'c> {
    writer: Option<&'w mut dyn Write>,
    output_hasher: Option<Sha256>,
    output_bytes: u64,
    cancel: Option<&'c dyn Fn() -> bool>,
    pending: Vec<u8>,
    emitting: bool,
    extracted_strings: u64,
}

impl<'w, 'c> StringsExtractor<'w, 'c> {
    fn new(writer: Option<&'w mut dyn Write>, cancel: Option<&'c dyn Fn() -> bool>) -> Self {
        let output_hasher = writer.as_ref().map(|_| Sha256::new());
        Self {
            writer,
            output_hasher,
            output_bytes: 0,
            cancel,
            pending: Vec::with_capacity(STRINGS_MIN_LENGTH),
            emitting: false,
            extracted_strings: 0,
        }
    }

    fn emit(&mut self, bytes: &[u8]) -> Result<(), ScanError> {
        if bytes.is_empty() {
            return Ok(());
        }
        if let Some(hasher) = self.output_hasher.as_mut() {
            hasher.update(bytes);
        }
        self.output_bytes += bytes.len() as u64;
        if let Some(writer) = self.writer.as_deref_mut() {
            writer.write_all(bytes)?;
        }
        Ok(())
    }

    fn finish_run(&mut self) -> Result<(), ScanError> {
        if self.emitting {
            self.emit(b"\n")?;
            self.extracted_strings += 1;
            self.emitting = false;
        }
        self.pending.clear();
        Ok(())
    }

    fn process_segment(&mut self, segment: &[u8]) -> Result<(), ScanError> {
        let len = segment.len();
        let mut index = 0usize;
        while index < len {
            if is_string_byte(segment[index]) {
                let start = index;
                while index < len && is_string_byte(segment[index]) {
                    index += 1;
                }
                let run = &segment[start..index];
                if self.emitting {
                    self.emit(run)?;
                } else if self.pending.len() + run.len() >= STRINGS_MIN_LENGTH {
                    let pending = std::mem::take(&mut self.pending);
                    self.emit(&pending)?;
                    self.emit(run)?;
                    self.emitting = true;
                } else {
                    self.pending.extend_from_slice(run);
                }
            } else {
                self.finish_run()?;
                index += 1;
            }
        }
        Ok(())
    }

    fn feed(&mut self, chunk: &[u8]) -> Result<(), ScanError> {
        let mut offset = 0usize;
        while offset < chunk.len() {
            if let Some(check) = self.cancel {
                if check() {
                    return Err(ScanError::Cancelled);
                }
            }
            let end = (offset + 65536).min(chunk.len());
            self.process_segment(&chunk[offset..end])?;
            offset = end;
        }
        Ok(())
    }

    fn finish(mut self) -> Result<StringsOutcome, ScanError> {
        if let Some(check) = self.cancel {
            if check() {
                return Err(ScanError::Cancelled);
            }
        }
        self.finish_run()?;
        Ok(StringsOutcome {
            output_bytes: self.output_bytes,
            output_sha256: self
                .output_hasher
                .take()
                .map(|hasher| hasher.finalize_hex()),
            extracted_strings: self.extracted_strings,
        })
    }
}

/// 在只读映射/内存字节上按固定块扫描（无文件读拷贝，堆占用恒定）。
fn scan_bytes_encoding_with_line_index(
    data: &[u8],
    encoding_id: &str,
    cancel: Option<&dyn Fn() -> bool>,
    writer: Option<&mut dyn Write>,
    progress: Option<&dyn Fn(u32)>,
    line_index: Option<LineIndexBuilder>,
) -> Result<(ScanOutcome, Option<LineIndexBuilder>), ScanError> {
    let mut scanner = StreamScanner::new_with_line_index(encoding_id, writer, cancel, line_index)?;
    let mut offset = 0usize;
    if let Some(callback) = progress {
        callback(0);
    }
    while offset < data.len() {
        let end = (offset + STREAM_CHUNK_BYTES).min(data.len());
        scanner.feed(&data[offset..end], false)?;
        offset = end;
        if let Some(callback) = progress {
            let pct = (((offset as u128) * 100) / data.len().max(1) as u128).min(100) as u32;
            callback(pct);
        }
    }
    scanner.finish_with_line_index()
}

fn scan_bytes_encoding(
    data: &[u8],
    encoding_id: &str,
    cancel: Option<&dyn Fn() -> bool>,
    writer: Option<&mut dyn Write>,
    progress: Option<&dyn Fn(u32)>,
) -> Result<ScanOutcome, ScanError> {
    scan_bytes_encoding_with_line_index(data, encoding_id, cancel, writer, progress, None)
        .map(|(outcome, _)| outcome)
}

fn file_identity(metadata: &fs::Metadata) -> (i64, i64) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        (metadata.dev() as i64, metadata.ino() as i64)
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // std 尚未稳定 Windows 卷序列号/文件索引；creation_time 在新建替换时变化。
        (metadata.creation_time() as i64, 0)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = metadata;
        (0, 0)
    }
}

fn mtime_ms(metadata: &fs::Metadata) -> i64 {
    metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

fn snapshot_from_metadata(
    resolved: &Path,
    metadata: &fs::Metadata,
    cutoff_byte: u64,
    sha256: String,
) -> TextFileSnapshot {
    let (device, inode) = file_identity(metadata);
    TextFileSnapshot {
        path: resolved.to_string_lossy().to_string(),
        device,
        inode,
        size: metadata.len(),
        mtime_ms: mtime_ms(metadata),
        cutoff_byte,
        sha256,
    }
}

fn looks_like_utf16(sample: &[u8], encoding_id: &str) -> bool {
    if encoding_id != "utf-16-le" && encoding_id != "utf-16-be" {
        return true;
    }
    if encoding_id == "utf-16-le" && sample.starts_with(b"\xFF\xFE") {
        return true;
    }
    if encoding_id == "utf-16-be" && sample.starts_with(b"\xFE\xFF") {
        return true;
    }
    if sample.len() < 4 {
        return false;
    }
    let pairs = sample.len() / 2;
    let threshold = ((pairs as f64) * 0.1).max(2.0) as usize;
    let even_nuls = sample.iter().step_by(2).filter(|&&b| b == 0).count();
    let odd_nuls = sample.iter().skip(1).step_by(2).filter(|&&b| b == 0).count();
    if encoding_id == "utf-16-le" {
        odd_nuls >= threshold && odd_nuls > even_nuls * 8
    } else {
        even_nuls >= threshold && even_nuls > odd_nuls * 8
    }
}

fn quick_sample_valid(sample: &[u8], encoding_id: &str) -> bool {
    if encoding_id == "utf-8" {
        let slice = if sample.starts_with(&[0xEF, 0xBB, 0xBF]) {
            &sample[3..]
        } else {
            sample
        };
        if slice.contains(&0) {
            return false;
        }
        return match std::str::from_utf8(slice) {
            Ok(_) => true,
            Err(error) => error.error_len().is_none(),
        };
    }
    if encoding_id == "utf-16-le" || encoding_id == "utf-16-be" {
        if sample.starts_with(&[0xFF, 0xFE]) || sample.starts_with(&[0xFE, 0xFF]) {
            return true;
        }
        return looks_like_utf16(sample, encoding_id);
    }
    let encoding = encoding::encoding_rs_for(encoding_id);
    let mut decoder = encoding.new_decoder_without_bom_handling();
    let mut output = String::with_capacity(sample.len() * 2 + 16);
    let (_, _, replaced) = decoder.decode_to_string(sample, &mut output, false);
    if replaced {
        return false;
    }
    !output.contains('\0')
}

fn classify_binary(scanner: &ScanOutcome, sample: &[u8]) -> (bool, &'static str) {
    if BINARY_SIGNATURES
        .iter()
        .any(|signature| sample.starts_with(signature))
    {
        return (true, "binary_signature");
    }
    let total = scanner.total_chars.max(1) as f64;
    let replacement = (scanner.invalid_bytes + scanner.nul_count) as f64;
    let control_ratio = scanner.control_count as f64 / total;
    let valid_like = (scanner.total_chars as f64 - replacement - scanner.control_count as f64)
        .max(0.0);
    let valid_text_ratio = valid_like / total;
    let replacement_ratio = replacement / total;
    if control_ratio > 0.25 || valid_text_ratio < 0.60 || replacement_ratio > 0.35 {
        return (true, "binary_content");
    }
    (false, "invalid_text")
}

pub(crate) fn normalize_requested_encoding(
    requested_encoding: Option<&str>,
) -> Result<Option<&'static str>, ValidationError> {
    match requested_encoding {
        None | Some("") | Some("auto") => Ok(None),
        Some(value) => match encoding::normalize_encoding(value) {
            Some(id) => Ok(Some(id)),
            None => Err(ValidationError::UnsupportedEncoding(value.to_string())),
        },
    }
}

fn inspect_internal(
    path: &Path,
    requested_encoding: Option<&str>,
    compute_hash: bool,
    cancel: Option<&dyn Fn() -> bool>,
    progress: Option<&dyn Fn(u32)>,
) -> Result<TextInspection, ValidationError> {
    let resolved = fs::canonicalize(path)?;
    let canonical_requested = normalize_requested_encoding(requested_encoding)?;
    // 只读映射：校验/检查按数据访问，无需把整文件拷贝进堆缓冲；内存仍只保留 ≤64KiB 样本与固定输出缓冲。
    let file = File::open(&resolved)?;
    let metadata = file.metadata()?;
    let mmap = if metadata.len() > 0 {
        Some(unsafe { MmapOptions::new().map(&file)? })
    } else {
        None
    };
    let data: &[u8] = mmap.as_ref().map(|m| &m[..]).unwrap_or(&[]);
    let (inspection, _) = inspect_data(
        data,
        &metadata,
        &resolved,
        canonical_requested,
        compute_hash,
        cancel,
        progress,
        false,
    )?;
    Ok(inspection)
}

pub(crate) fn inspect_mapped_quick_for_open(
    data: &[u8],
    metadata: &fs::Metadata,
    resolved: &Path,
    canonical_requested: Option<&str>,
    cancel: Option<&dyn Fn() -> bool>,
    progress: Option<&dyn Fn(u32)>,
) -> Result<(TextInspection, Option<LineIndex>), ValidationError> {
    inspect_data(
        data,
        metadata,
        resolved,
        canonical_requested,
        false,
        cancel,
        progress,
        true,
    )
}

pub(crate) fn inspect_full_for_open(
    path: &Path,
    requested_encoding: Option<&str>,
    cancel: Option<&dyn Fn() -> bool>,
    progress: Option<&dyn Fn(u32)>,
) -> Result<TextInspection, ValidationError> {
    inspect_internal(path, requested_encoding, true, cancel, progress)
}

fn inspect_data(
    data: &[u8],
    metadata: &fs::Metadata,
    resolved: &Path,
    canonical_requested: Option<&str>,
    compute_hash: bool,
    cancel: Option<&dyn Fn() -> bool>,
    progress: Option<&dyn Fn(u32)>,
    collect_index: bool,
) -> Result<(TextInspection, Option<LineIndex>), ValidationError> {
    let sample_len = data.len().min(65536);
    let sample = &data[..sample_len];
    let detected = if canonical_requested.is_none() {
        Some(encoding::detect_encoding(sample))
    } else {
        None
    };
    let primary_id: String = match canonical_requested {
        Some(requested) => requested.to_string(),
        None => detected.as_ref().map(|d| d.encoding.clone()).unwrap_or_else(|| "utf-8".into()),
    };
    let primary_source = match canonical_requested {
        Some(_) => "user".to_string(),
        None => detected
            .as_ref()
            .map(|d| d.source.clone())
            .unwrap_or_else(|| "fallback".into()),
    };
    let primary = primary_id.as_str();
    let primary_spec: EncodingSpec = encoding::spec(primary);
    let requested_label = canonical_requested.unwrap_or("auto").to_string();
    let spec_by_id = |id: &str| -> EncodingSpec { encoding::spec(id) };

    let (primary_outcome, index_builder) = if collect_index && primary == "utf-8" {
        #[cfg(test)]
        crate::source::test_probe::record_open_index_builder();
        let builder = LineIndexBuilder::new(
            data.len() as u64,
            encoding::bom_length(data, "utf-8"),
            b"\n",
        );
        scan_bytes_encoding_with_line_index(
            data,
            primary,
            cancel,
            None,
            progress,
            Some(builder),
        )?
    } else {
        (
            scan_bytes_encoding(data, primary, cancel, None, progress)?,
            None,
        )
    };

    let make_result = |status: &str, encoding_id: &str, source: Option<&str>, outcome: &ScanOutcome, snapshot: Option<TextFileSnapshot>, extra: TextInspectionExtra| -> TextInspection {
        let sp = spec_by_id(encoding_id);
        TextInspection {
            schema_version: INSPECTION_SCHEMA_VERSION,
            status: status.to_string(),
            encoding: encoding_id.to_string(),
            encoding_label: sp.label.to_string(),
            requested_encoding: requested_label.clone(),
            encoding_source: source.map(str::to_string),
            invalid_bytes: outcome.invalid_bytes,
            nul_count: outcome.nul_count,
            max_invalid_span: outcome.max_invalid_span,
            samples: outcome.samples.clone(),
            convertible: extra.convertible,
            policies: extra.policies,
            candidate_encodings: extra.candidate_encodings,
            recommended_encoding: extra.recommended_encoding,
            alternate_encodings: extra.alternate_encodings,
            policy_id: extra.policy_id,
            preview: outcome.preview.clone(),
            preview_truncated: outcome.preview_truncated,
            snapshot,
            reason: extra.reason,
        }
    };

    let snapshot = if compute_hash {
        let mut hasher = Sha256::new();
        hasher.update(data);
        Some(snapshot_from_metadata(
            resolved,
            metadata,
            metadata.len(),
            hasher.finalize_hex(),
        ))
    } else {
        None
    };

    let inspection = (move || -> Result<TextInspection, ValidationError> {
        if primary_outcome.invalid_bytes == 0 && primary_outcome.nul_count == 0 {
            let (is_binary, binary_reason) = if primary_outcome.total_chars > 0 {
                classify_binary(&primary_outcome, sample)
            } else {
                (false, "valid_text")
            };
            if is_binary {
                return Ok(make_result(
                    "binary",
                    primary,
                    Some(&primary_source),
                    &primary_outcome,
                    snapshot,
                    binary_inspection_extra(binary_reason),
                ));
            }
            return Ok(make_result(
                "valid",
                primary,
                Some(&primary_source),
                &primary_outcome,
                snapshot,
                TextInspectionExtra {
                    convertible: false,
                    policies: Vec::new(),
                    candidate_encodings: Vec::new(),
                    recommended_encoding: None,
                    alternate_encodings: Vec::new(),
                    policy_id: None,
                    reason: Some("valid_text".into()),
                },
            ));
        }

        // 首选编码失败：尝试其他支持编码。任一编码完整合法时直接归为 valid（自动）或 encoding_mismatch（显式错选）。
        let mut alternate_candidates: Vec<&'static str> = Vec::new();
        let primary_bom = primary_spec.bom;
        let primary_has_matching_bom = !primary_bom.is_empty() && sample.starts_with(primary_bom);
        for item in encoding::SUPPORTED_ENCODINGS {
            if item.id == primary || primary_has_matching_bom {
                continue;
            }
            if !looks_like_utf16(sample, item.id) {
                continue;
            }
            if quick_sample_valid(sample, item.id) {
                alternate_candidates.push(item.id);
            }
        }
        let mut valid_alternates: Vec<String> = Vec::new();
        let mut first_alternate_outcome: Option<ScanOutcome> = None;
        for candidate in alternate_candidates {
            let outcome = scan_bytes_encoding(data, candidate, cancel, None, None)?;
            if outcome.invalid_bytes == 0 && outcome.nul_count == 0 {
                valid_alternates.push(candidate.to_string());
                if canonical_requested.is_none() && first_alternate_outcome.is_none() {
                    first_alternate_outcome = Some(outcome);
                }
                if canonical_requested.is_some() {
                    continue;
                }
                break;
            }
        }
        if !valid_alternates.is_empty() {
            if canonical_requested.is_none() {
                let alt = valid_alternates[0].clone();
                if let Some(outcome) = first_alternate_outcome {
                    return Ok(make_result(
                        "valid",
                        &alt,
                        Some("detected"),
                        &outcome,
                        snapshot,
                        TextInspectionExtra {
                            convertible: false,
                            policies: Vec::new(),
                            candidate_encodings: Vec::new(),
                            recommended_encoding: None,
                            alternate_encodings: Vec::new(),
                            policy_id: None,
                            reason: Some("alternate_encoding_valid".into()),
                        },
                    ));
                }
            }
            let candidates: Vec<EncodingCandidate> = valid_alternates
                .iter()
                .map(|id| {
                    let sp = spec_by_id(id);
                    EncodingCandidate {
                        id: id.clone(),
                        label: sp.label.to_string(),
                    }
                })
                .collect();
            return Ok(make_result(
                "encoding_mismatch",
                primary,
                Some(&primary_source),
                &primary_outcome,
                snapshot,
                TextInspectionExtra {
                    convertible: false,
                    policies: Vec::new(),
                    candidate_encodings: candidates,
                    recommended_encoding: valid_alternates.first().cloned(),
                    alternate_encodings: valid_alternates,
                    policy_id: None,
                    reason: Some("selected_encoding_invalid_but_other_encoding_valid".into()),
                },
            ));
        }

        let (is_binary, binary_reason) = classify_binary(&primary_outcome, sample);
        if is_binary {
            return Ok(make_result(
                "binary",
                primary,
                Some(&primary_source),
                &primary_outcome,
                snapshot,
                binary_inspection_extra(binary_reason),
            ));
        }

        let policies = vec![ConversionPolicy {
            id: DEFAULT_POLICY_ID.into(),
            label: "替换非法字节与 NUL".into(),
            description: "每个无法解码的字节替换为 U+FFFD（�），解码得到的 NUL 替换为 U+2400（␀）；其余字符与换行保持不变。".into(),
            lossy: true,
        }];
        let reason = if primary_outcome.invalid_bytes > 0 && primary_outcome.nul_count > 0 {
            "invalid_bytes_and_nul"
        } else if primary_outcome.nul_count > 0 {
            "nul_characters"
        } else {
            "invalid_byte_sequences"
        };
        Ok(make_result(
            "invalid_text",
            primary,
            Some(&primary_source),
            &primary_outcome,
            snapshot,
            TextInspectionExtra {
                convertible: true,
                policies,
                candidate_encodings: Vec::new(),
                recommended_encoding: None,
                alternate_encodings: Vec::new(),
                policy_id: Some(DEFAULT_POLICY_ID.into()),
                reason: Some(reason.into()),
            },
        ))
    })()?;

    let index = if inspection.status == "valid" && inspection.encoding == "utf-8" {
        index_builder.map(|builder| builder.finish(data.ends_with(b"\n")))
    } else {
        None
    };
    Ok((inspection, index))
}

struct TextInspectionExtra {
    convertible: bool,
    policies: Vec<ConversionPolicy>,
    candidate_encodings: Vec<EncodingCandidate>,
    recommended_encoding: Option<String>,
    alternate_encodings: Vec<String>,
    policy_id: Option<String>,
    reason: Option<String>,
}

/// 二进制文件不直接打开/自动转换，但提供显式确认的可读字符串兜底提取。
fn binary_inspection_extra(binary_reason: &str) -> TextInspectionExtra {
    TextInspectionExtra {
        convertible: true,
        policies: vec![strings_extraction_policy()],
        candidate_encodings: Vec::new(),
        recommended_encoding: None,
        alternate_encodings: Vec::new(),
        policy_id: Some(EXTRACT_STRINGS_POLICY_ID.into()),
        reason: Some(binary_reason.to_string()),
    }
}

/// 完整严格校验并返回版本化检查结果；只读、无持久化副作用。
pub fn inspect_log_file(
    path: &Path,
    requested_encoding: Option<&str>,
    cancel: Option<&dyn Fn() -> bool>,
) -> Result<TextInspection, ValidationError> {
    inspect_internal(path, requested_encoding, true, cancel, None)
}

/// 打开文件前的快速严格校验：合法时无需计算快照哈希；非法时返回完整检查结果。
pub fn validate_log_file(
    path: &Path,
    requested_encoding: Option<&str>,
) -> Result<TextInspection, ValidationError> {
    validate_log_file_with_progress(path, requested_encoding, None)
}

/// 带扫描进度回调的严格校验（进度 0..=100；快速扫描合法时到 85，完整路径到 95，
/// 剩余 5% 由调用方在索引构建完成后补 100）。
pub fn validate_log_file_with_progress(
    path: &Path,
    requested_encoding: Option<&str>,
    progress: Option<&dyn Fn(u32)>,
) -> Result<TextInspection, ValidationError> {
    if let Some(callback) = progress {
        let quick_progress = |pct: u32| callback((pct.min(100) as u64 * 85 / 100) as u32);
        let quick = inspect_internal(
            path,
            requested_encoding,
            false,
            None,
            Some(&quick_progress),
        )?;
        if quick.status == "valid" {
            callback(85);
            return Ok(quick);
        }
        let full_progress = |pct: u32| {
            callback(85 + (pct.min(100) as u64 * 10 / 100) as u32);
        };
        let full = inspect_internal(
            path,
            requested_encoding,
            true,
            None,
            Some(&full_progress),
        )?;
        callback(95);
        Ok(full)
    } else {
        let quick = inspect_internal(path, requested_encoding, false, None, None)?;
        if quick.status == "valid" {
            return Ok(quick);
        }
        inspect_internal(path, requested_encoding, true, None, None)
    }
}


fn resolve_managed_dir(source_path: &Path) -> Option<PathBuf> {
    let source_dir = source_path
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let canonical_source = fs::canonicalize(source_dir).ok()?;
    // 逐级校验/创建 `.loglayer/converted`：符号链接逃逸/被普通文件占用时返回 None 走回退目录，
    // 且不会跟随符号链接在源目录之外产生目录或文件。
    let primary =
        crate::managed_dir::ensure_managed_dir(&canonical_source, &[".loglayer", "converted"])
            .ok()?;
    cleanup_conversion_dir(&primary, Duration::from_secs(3600));
    Some(primary)
}

fn fallback_user_scope() -> String {
    crate::managed_dir::user_scope_component()
}

fn fallback_conversion_dir_in(temp_root: &Path) -> std::io::Result<PathBuf> {
    // 回退临时目录必须按用户隔离、逐级拒绝符号链接并收紧为私有目录，
    // 防止 /tmp 预置符号链接/宽权限目录劫持输出或泄漏转换日志。
    crate::managed_dir::managed_temp_subdir(temp_root, "converted")
}

fn resolve_conversion_output_dir_in(
    source_path: &Path,
    temp_root: &Path,
) -> Result<PathBuf, ConversionError> {
    if let Some(primary) = resolve_managed_dir(source_path) {
        return Ok(primary);
    }
    let fallback = fallback_conversion_dir_in(temp_root)?;
    cleanup_conversion_dir(&fallback, Duration::from_secs(3600));
    Ok(fallback)
}

/// 优先工作区 `.loglayer/converted`，不可写或逃逸源目录时回退受管临时目录。
pub fn resolve_conversion_output_dir(source_path: &Path) -> Result<PathBuf, ConversionError> {
    resolve_conversion_output_dir_in(source_path, &std::env::temp_dir())
}

fn set_dir_permissions(path: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o700))?;
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
    Ok(())
}

fn set_file_permissions(path: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
    Ok(())
}

static TOKEN_COUNTER: AtomicU64 = AtomicU64::new(1);

fn random_token() -> String {
    let mut bytes = [0u8; 8];
    if getrandom::fill(&mut bytes).is_err() {
        let counter = TOKEN_COUNTER.fetch_add(1, Ordering::Relaxed);
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0);
        bytes = (now ^ counter.rotate_left(17)).to_le_bytes();
    } else {
        bytes[..4].copy_from_slice(
            &((TOKEN_COUNTER.fetch_add(1, Ordering::Relaxed) as u32).to_le_bytes()),
        );
    }
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn verify_derived_output(path: &Path) -> Result<String, ConversionError> {
    let file = File::open(path)?;
    let mut reader = BufReader::with_capacity(COPY_CHUNK_BYTES, file);
    let mut buffer = vec![0u8; 65536];
    // pending 仅保留首块 BOM 判断所需字节或跨块未完成的 UTF-8 尾字节；只对完整前缀哈希，避免尾字节重复计入。
    let mut pending: Vec<u8> = Vec::new();
    let mut hasher = Sha256::new();
    let mut bom_checked = false;
    loop {
        let read = reader.read(&mut buffer)?;
        if read > 0 {
            pending.extend_from_slice(&buffer[..read]);
        }
        if !bom_checked {
            if pending.len() < 3 && read > 0 {
                continue;
            }
            bom_checked = true;
            if pending.starts_with(&[0xEF, 0xBB, 0xBF]) {
                return Err(ConversionError::OutputInvalid(
                    "converted output must not contain BOM".into(),
                ));
            }
        }
        if !pending.is_empty() {
            let complete_len = match std::str::from_utf8(&pending) {
                Ok(_) => pending.len(),
                Err(error) => {
                    if error.error_len().is_some() {
                        return Err(ConversionError::OutputInvalid(
                            "converted output is not strict UTF-8 without NUL".into(),
                        ));
                    }
                    error.valid_up_to()
                }
            };
            let complete = &pending[..complete_len];
            if complete.contains(&0) {
                return Err(ConversionError::OutputInvalid(
                    "converted output is not strict UTF-8 without NUL".into(),
                ));
            }
            hasher.update(complete);
            if complete_len < pending.len() {
                if read == 0 {
                    return Err(ConversionError::OutputInvalid(
                        "converted output is not strict UTF-8 without NUL".into(),
                    ));
                }
                pending = pending[complete_len..].to_vec();
            } else {
                pending.clear();
            }
        }
        if read == 0 {
            if !pending.is_empty() {
                return Err(ConversionError::OutputInvalid(
                    "converted output is not strict UTF-8 without NUL".into(),
                ));
            }
            break;
        }
    }
    Ok(hasher.finalize_hex())
}

struct ConversionStats {
    output_bytes: u64,
    output_sha256: Option<String>,
    invalid_bytes: u64,
    nul_count: u64,
    extracted_strings: u64,
}

impl From<ScanOutcome> for ConversionStats {
    fn from(outcome: ScanOutcome) -> Self {
        Self {
            output_bytes: outcome.output_bytes,
            output_sha256: outcome.output_sha256,
            invalid_bytes: outcome.invalid_bytes,
            nul_count: outcome.nul_count,
            extracted_strings: 0,
        }
    }
}

impl From<StringsOutcome> for ConversionStats {
    fn from(outcome: StringsOutcome) -> Self {
        Self {
            output_bytes: outcome.output_bytes,
            output_sha256: outcome.output_sha256,
            invalid_bytes: 0,
            nul_count: 0,
            extracted_strings: outcome.extracted_strings,
        }
    }
}

/// 将已确认快照转换成新的合法 UTF-8 文本并原子发布记录。
pub fn convert_log_file_snapshot(
    source_path: &Path,
    snapshot: &TextFileSnapshot,
    encoding: Option<&str>,
    policy_id: &str,
    output_dir: &Path,
    cancel_check: Option<&dyn Fn() -> bool>,
) -> Result<ConversionRecord, ConversionError> {
    if !is_supported_conversion_policy(policy_id) {
        return Err(ConversionError::InvalidInput(format!(
            "Unsupported conversion policy: {policy_id:?}"
        )));
    }
    let extract_strings = policy_id == EXTRACT_STRINGS_POLICY_ID;
    let canonical = match encoding {
        None | Some("") => "utf-8".to_string(),
        Some(value) => encoding::normalize_encoding(value)
            .map(str::to_string)
            .ok_or_else(|| {
                ConversionError::InvalidInput(format!("Unsupported encoding: {value:?}"))
            })?,
    };
    if snapshot.cutoff_byte > snapshot.size {
        return Err(ConversionError::InvalidInput("invalid snapshot".into()));
    }
    let resolved = fs::canonicalize(source_path)?;
    let mut file = File::open(&resolved)?;
    let metadata = file.metadata()?;
    let (device, inode) = file_identity(&metadata);
    if snapshot.inode != 0 && snapshot.inode != inode {
        return Err(ConversionError::SourceChanged(
            "source inode changed since confirmation".into(),
        ));
    }
    if snapshot.device != 0 && snapshot.device != device {
        return Err(ConversionError::SourceChanged(
            "source device changed since confirmation".into(),
        ));
    }
    if metadata.len() < snapshot.cutoff_byte {
        return Err(ConversionError::SourceChanged(
            "source was truncated since confirmation".into(),
        ));
    }
    // 先分块校验确认截止前缀的 SHA-256（固定 1MiB 缓冲，内存不随文件大小增长）。
    let input_hash = {
        file.seek(SeekFrom::Start(0))?;
        let mut hasher = Sha256::new();
        let mut buffer = vec![0u8; STREAM_CHUNK_BYTES];
        let mut remaining = snapshot.cutoff_byte;
        while remaining > 0 {
            let want = remaining.min(buffer.len() as u64) as usize;
            let read = file.read(&mut buffer[..want])?;
            if read == 0 {
                return Err(ConversionError::SourceChanged(
                    "source was truncated since confirmation".into(),
                ));
            }
            hasher.update(&buffer[..read]);
            remaining -= read as u64;
        }
        hasher.finalize_hex()
    };
    if !snapshot.sha256.eq_ignore_ascii_case(&input_hash) {
        return Err(ConversionError::SourceChanged(
            "source content changed since confirmation".into(),
        ));
    }
    if let Some(check) = cancel_check {
        if check() {
            return Err(ConversionError::Cancelled);
        }
    }
    fs::create_dir_all(output_dir)?;
    let _ = set_dir_permissions(output_dir);
    let token = random_token();
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    let final_name = format!("converted-{}-{token}.log", now_ms / 1000);
    let final_path = output_dir.join(&final_name);
    let record_path = output_dir.join(format!("{final_name}.json"));
    let tmp_path = output_dir.join(format!(".tmp-{token}.log"));
    let tmp_record = output_dir.join(format!(".tmp-{token}.json"));

    let result = (|| -> Result<ConversionRecord, ConversionError> {
        let out_file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp_path)?;
        let _ = set_file_permissions(&tmp_path);
        let mut writer = BufWriter::with_capacity(COPY_CHUNK_BYTES, out_file);
        file.seek(SeekFrom::Start(0))?;
        let mut buffer = vec![0u8; STREAM_CHUNK_BYTES];
        // 边转换边对实际读取的截止前缀计算 SHA-256，流式结束前与确认快照比对，
        // 防止预检之后、转换读取之前文件被原地改写（同 inode/大小）而产出与确认不符的内容。
        let mut input_hasher = Sha256::new();
        let mut remaining = snapshot.cutoff_byte;
        let outcome: ConversionStats = if extract_strings {
            let mut extractor = StringsExtractor::new(Some(&mut writer), cancel_check);
            while remaining > 0 {
                let want = remaining.min(buffer.len() as u64) as usize;
                let read = file.read(&mut buffer[..want])?;
                if read == 0 {
                    return Err(ConversionError::SourceChanged(
                        "source was truncated since confirmation".into(),
                    ));
                }
                input_hasher.update(&buffer[..read]);
                extractor.feed(&buffer[..read])?;
                remaining -= read as u64;
            }
            extractor.finish()?.into()
        } else {
            let mut scanner = StreamScanner::new(&canonical, Some(&mut writer), cancel_check)?;
            while remaining > 0 {
                let want = remaining.min(buffer.len() as u64) as usize;
                let read = file.read(&mut buffer[..want])?;
                if read == 0 {
                    return Err(ConversionError::SourceChanged(
                        "source was truncated since confirmation".into(),
                    ));
                }
                input_hasher.update(&buffer[..read]);
                scanner.feed(&buffer[..read], false)?;
                remaining -= read as u64;
            }
            scanner.finish()?.into()
        };
        if !snapshot
            .sha256
            .eq_ignore_ascii_case(&input_hasher.finalize_hex())
        {
            return Err(ConversionError::SourceChanged(
                "source content changed during conversion".into(),
            ));
        }
        writer.flush()?;
        let out_file = writer.into_inner().map_err(|error| error.into_error())?;
        out_file.sync_all()?;
        drop(out_file);
        if outcome.output_bytes != 0 || true {
            // 校验输出严格合法 UTF-8、无 BOM/NUL，并核对哈希。
            let verified = verify_derived_output(&tmp_path)?;
            let output_hash = outcome
                .output_sha256
                .clone()
                .ok_or_else(|| ConversionError::OutputInvalid("missing output hash".into()))?;
            if verified != output_hash {
                return Err(ConversionError::OutputInvalid(
                    "converted output hash mismatch".into(),
                ));
            }
        }
        let current = fs::metadata(&resolved)?;
        let (cur_dev, cur_ino) = file_identity(&current);
        if cur_dev != device || cur_ino != inode {
            return Err(ConversionError::SourceChanged(
                "source was replaced during conversion".into(),
            ));
        }
        if let Some(check) = cancel_check {
            if check() {
                return Err(ConversionError::Cancelled);
            }
        }
        fs::rename(&tmp_path, &final_path)?;
        let _ = set_file_permissions(&final_path);
        if let Some(check) = cancel_check {
            if check() {
                return Err(ConversionError::Cancelled);
            }
        }
        let output_sha = outcome
            .output_sha256
            .clone()
            .unwrap_or_default();
        let replacements_json = if extract_strings {
            serde_json::json!({
                "extractedStrings": outcome.extracted_strings,
                "total": outcome.extracted_strings,
            })
        } else {
            serde_json::json!({
                "invalidBytes": outcome.invalid_bytes,
                "nulCount": outcome.nul_count,
                "total": outcome.invalid_bytes + outcome.nul_count,
            })
        };
        let record_json = serde_json::json!({
            "schemaVersion": CONVERSION_SCHEMA_VERSION,
            "sourcePath": resolved.to_string_lossy(),
            "sourceSnapshot": {
                "path": resolved.to_string_lossy(),
                "device": snapshot.device,
                "inode": snapshot.inode,
                "size": snapshot.size,
                "mtimeMs": snapshot.mtime_ms,
                "cutoffByte": snapshot.cutoff_byte,
                "sha256": snapshot.sha256,
            },
            "encoding": canonical,
            "policyId": policy_id,
            "inputBytes": snapshot.cutoff_byte,
            "outputBytes": outcome.output_bytes,
            "outputSha256": output_sha,
            "replacements": replacements_json,
            "createdAt": now_ms,
            "outputPath": final_path.to_string_lossy(),
            "recordPath": record_path.to_string_lossy(),
            "outputFile": final_name,
        });
        let mut record_file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp_record)?;
        let _ = set_file_permissions(&tmp_record);
        record_file.write_all(serde_json::to_string_pretty(&record_json).unwrap_or_default().as_bytes())?;
        record_file.sync_all()?;
        drop(record_file);
        if let Some(check) = cancel_check {
            if check() {
                return Err(ConversionError::Cancelled);
            }
        }
        fs::rename(&tmp_record, &record_path)?;
        let _ = set_file_permissions(&record_path);
        if let Some(check) = cancel_check {
            if check() {
                let _ = fs::remove_file(&final_path);
                let _ = fs::remove_file(&record_path);
                return Err(ConversionError::Cancelled);
            }
        }
        let mut replacements = BTreeMap::new();
        if extract_strings {
            replacements.insert("extractedStrings".into(), outcome.extracted_strings);
            replacements.insert("total".into(), outcome.extracted_strings);
        } else {
            replacements.insert("invalidBytes".into(), outcome.invalid_bytes);
            replacements.insert("nulCount".into(), outcome.nul_count);
            replacements.insert("total".into(), outcome.invalid_bytes + outcome.nul_count);
        }
        Ok(ConversionRecord {
            source_path: resolved.to_string_lossy().to_string(),
            output_path: final_path.to_string_lossy().to_string(),
            record_path: record_path.to_string_lossy().to_string(),
            output_file: final_name,
            encoding: canonical,
            policy_id: policy_id.to_string(),
            input_bytes: snapshot.cutoff_byte,
            output_bytes: outcome.output_bytes,
            output_sha256: output_sha,
            replacements,
            created_at_ms: now_ms,
            snapshot: snapshot.clone(),
        })
    })();

    if result.is_err() {
        let _ = fs::remove_file(&tmp_path);
        let _ = fs::remove_file(&tmp_record);
        if matches!(result, Err(ConversionError::Cancelled)) {
            let _ = fs::remove_file(&final_path);
            let _ = fs::remove_file(&record_path);
        }
    }
    result
}

/// 清理受管转换目录内的陈旧 `.tmp-*` 与孤立派生/记录文件（mtime 早于 max_age；max_age 为零时全部清理）。
fn cleanup_conversion_dir(dir: &Path, max_age: Duration) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let is_older = |path: &Path| -> bool {
        if max_age.is_zero() {
            return true;
        }
        fs::metadata(path)
            .and_then(|meta| meta.modified())
            .ok()
            .and_then(|modified| SystemTime::now().duration_since(modified).ok())
            .map(|age| age >= max_age)
            .unwrap_or(false)
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let path = entry.path();
        if name.starts_with(".tmp-") {
            if is_older(&path) {
                let _ = fs::remove_file(&path);
            }
        } else if name.starts_with("converted-") && name.ends_with(".log") {
            if !is_older(&path) {
                continue;
            }
            let record = path.with_file_name(format!("{name}.json"));
            if !record.is_file() {
                let _ = fs::remove_file(&path);
            }
        } else if name.starts_with("converted-") && name.ends_with(".log.json") {
            if !is_older(&path) {
                continue;
            }
            let derived = path.with_file_name(name.trim_end_matches(".json"));
            if !derived.is_file() {
                let _ = fs::remove_file(&path);
            }
        }
    }
}

pub fn cleanup_startup_conversions() {
    let scope = format!("loglayer-{}", fallback_user_scope());
    let temp_root = std::env::temp_dir();
    // 仅清理通过安全校验（非符号链接且私有）的回退目录；未创建/不安全时不做任何删除。
    let Ok(fallback) =
        crate::managed_dir::validate_managed_dir(&temp_root, &[&scope, "converted"], true, false)
    else {
        return;
    };
    cleanup_conversion_dir(&fallback, Duration::ZERO);
}

/// 读取派生文件旁的转换记录并映射为前端展示的元数据（来源追溯）。
pub fn converted_metadata_for(derived_path: &Path) -> Option<ConvertedFromMetadata> {
    let record_path = PathBuf::from(format!("{}.json", derived_path.to_string_lossy()));
    // 记录文件必须是真实普通文件，拒绝预置符号链接读取派生文件外部 JSON。
    let meta = fs::symlink_metadata(&record_path).ok()?;
    if meta.file_type().is_symlink() || !meta.file_type().is_file() {
        return None;
    }
    let text = fs::read_to_string(&record_path).ok()?;
    let value: serde_json::Value = serde_json::from_str(&text).ok()?;
    if value.get("schemaVersion").and_then(|v| v.as_u64()) != Some(CONVERSION_SCHEMA_VERSION as u64) {
        return None;
    }
    let output_path = value.get("outputPath").and_then(|v| v.as_str())?;
    let matches = if let (Ok(left), Ok(right)) = (fs::canonicalize(output_path), fs::canonicalize(derived_path)) {
        left == right
    } else {
        Path::new(output_path) == derived_path
    };
    if !matches {
        return None;
    }
    let source_path = value.get("sourcePath").and_then(|v| v.as_str())?.to_string();
    let source_name = Path::new(&source_path)
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_default();
    let mut replacements = BTreeMap::new();
    if let Some(map) = value.get("replacements").and_then(|v| v.as_object()) {
        for (key, item) in map {
            if let Some(number) = item.as_u64() {
                replacements.insert(key.clone(), number);
            }
        }
    }
    let snapshot = value.get("sourceSnapshot");
    Some(ConvertedFromMetadata {
        source_path,
        source_name,
        encoding: value.get("encoding").and_then(|v| v.as_str()).map(str::to_string),
        policy_id: value.get("policyId").and_then(|v| v.as_str()).map(str::to_string),
        converted_at: value.get("createdAt").and_then(|v| v.as_i64()),
        source_sha256: snapshot
            .and_then(|s| s.get("sha256"))
            .and_then(|v| v.as_str())
            .map(str::to_string),
        output_sha256: value
            .get("outputSha256")
            .and_then(|v| v.as_str())
            .map(str::to_string),
        replacements,
        record_path: value
            .get("recordPath")
            .and_then(|v| v.as_str())
            .map(str::to_string)
            .unwrap_or_else(|| record_path.to_string_lossy().to_string()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_temp(name: &str, data: &[u8]) -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(name);
        std::fs::write(&path, data).unwrap();
        (dir, path)
    }

    #[test]
    fn legal_encodings_are_valid_even_with_zero_bytes() {
        let text = "2026-12-26 10:00:00 ERROR 正常日志\n2026-12-26 10:00:01 INFO ok\n";
        let cases: Vec<(&str, Vec<u8>, Option<&str>, &str)> = vec![
            (
                "utf8-bom.log",
                [b"\xEF\xBB\xBF".as_slice(), text.as_bytes()].concat(),
                None,
                "utf-8",
            ),
            (
                "gbk.log",
                encoding_rs::GBK.encode(text).0.into_owned(),
                None,
                "gbk",
            ),
            (
                "u16le.log",
                [b"\x81\xfe".as_slice(), &text.encode_utf16().flat_map(|u| u.to_le_bytes()).collect::<Vec<_>>()].concat(),
                None,
                "utf-16-le",
            ),
        ];
        for (name, data, requested, expected) in cases {
            let (_dir, path) = write_temp(name, &data);
            let result = inspect_log_file(&path, requested, None).unwrap();
            assert_eq!(result.status, "valid", "{name}");
            assert_eq!(result.encoding, expected, "{name}");
            assert_eq!(result.invalid_bytes, 0);
            assert_eq!(result.nul_count, 0);
        }
    }

    #[test]
    fn corrupt_and_nul_text_are_convertible() {
        let (_dir, path) = write_temp(
            "corrupt.log",
            b"2026-12-26 ERROR bad \x81\x00 byte\n2026-12-26 INFO normal line\n",
        );
        let result = inspect_log_file(&path, Some("utf-8"), None).unwrap();
        assert_eq!(result.status, "invalid_text");
        assert!(result.convertible);
        assert_eq!(result.invalid_bytes, 1);
        assert_eq!(result.nul_count, 1);
        assert_eq!(result.policy_id.as_deref(), Some(DEFAULT_POLICY_ID));
        assert_eq!(result.samples[0].kind, "invalid_byte");
        assert_eq!(result.samples[0].byte_offset, 21);
        assert!(result.preview.contains('\u{FFFD}'));

        let (_dir2, nul) = write_temp("nul.log", b"hello world!\n\x00");
        let result = inspect_log_file(&nul, None, None).unwrap();
        assert_eq!(result.status, "invalid_text");
        assert_eq!(result.encoding, "utf-8");
        assert_eq!(result.nul_count, 1);
        assert!(result.preview.contains('\u{2400}'));
    }

    #[test]
    fn binary_offers_string_extraction_policy() {
        let cases = [
            b"\x7fELF\x02\x01\x01\x00".to_vec(),
            b"\x89PNG\r\n\x1a\n\x00\x00".to_vec(),
            [1u8, 2, 3, 4].repeat(20),
        ];
        for (index, data) in cases.iter().enumerate() {
            let (_dir, path) = write_temp(&format!("binary-{index}.bin"), data);
            let result = inspect_log_file(&path, None, None).unwrap();
            assert_eq!(result.status, "binary", "case {index}");
            assert!(
                result.convertible,
                "case {index}: 二进制文件应提供可读字符串兜底提取转换"
            );
            assert_eq!(
                result.policy_id.as_deref(),
                Some("extract-printable-strings-v1"),
                "case {index}"
            );
            assert!(
                result
                    .policies
                    .iter()
                    .any(|policy| policy.id == "extract-printable-strings-v1"),
                "case {index}"
            );
            assert!(result.snapshot.is_some(), "inspect_log_file 应返回快照");
        }
    }

    #[test]
    fn binary_string_extraction_writes_printable_runs_and_record() {
        let original = b"\x7fELF\x02\x01\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00hello-token\x00ab\x00abcd\x00tail\x00";
        let (dir, path) = write_temp("core-strings.log", original);
        let inspection = inspect_log_file(&path, None, None).unwrap();
        assert_eq!(inspection.status, "binary");
        let snapshot = inspection.snapshot.clone().expect("snapshot");
        let outdir = dir.path().join(".loglayer").join("converted");

        let cancelled = convert_log_file_snapshot(
            &path,
            &snapshot,
            Some("utf-8"),
            "extract-printable-strings-v1",
            &outdir,
            Some(&|| true),
        )
        .unwrap_err();
        assert!(matches!(cancelled, ConversionError::Cancelled));
        assert!(
            !outdir.exists() || std::fs::read_dir(&outdir).unwrap().next().is_none(),
            "取消后不得留下派生文件或临时产物"
        );

        let record = convert_log_file_snapshot(
            &path,
            &snapshot,
            Some("utf-8"),
            "extract-printable-strings-v1",
            &outdir,
            None,
        )
        .unwrap();
        assert_eq!(record.policy_id, "extract-printable-strings-v1");
        assert_eq!(
            record.replacements.get("extractedStrings"),
            Some(&3),
            "应提取 hello-token / abcd / tail 三条"
        );
        assert_eq!(record.replacements.get("total"), Some(&3));
        let output = std::fs::read(&record.output_path).unwrap();
        assert_eq!(output, b"hello-token\nabcd\ntail\n");
        assert!(!output.starts_with(&[0xEF, 0xBB, 0xBF]));
        assert!(!output.contains(&0));
        assert_eq!(&std::fs::read(&path).unwrap(), original);
        let record_json: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(&record.record_path).unwrap(),
        )
        .unwrap();
        assert_eq!(
            record_json["replacements"],
            serde_json::json!({"extractedStrings": 3, "total": 3})
        );
        assert_eq!(record_json["policyId"], "extract-printable-strings-v1");
        assert_eq!(
            record_json["outputSha256"],
            serde_json::json!(record.output_sha256)
        );
    }

    #[test]
    fn binary_string_extraction_matches_strings_rules_across_chunk_boundary() {
        let mut data = b"\x7fELF".to_vec();
        data.resize(STREAM_CHUNK_BYTES - 2, 0);
        data.extend_from_slice(b"abcdef");
        data.push(0);
        data.extend_from_slice(b"aa\tbb\0");
        data.extend_from_slice(b"   \0");
        data.extend_from_slice(b"    \0");
        data.extend_from_slice(b"xy\0");
        data.extend_from_slice(b"wxyz");
        let (dir, path) = write_temp("core-boundary.log", &data);
        let inspection = inspect_log_file(&path, None, None).unwrap();
        assert_eq!(inspection.status, "binary");
        let snapshot = inspection.snapshot.clone().unwrap();
        let outdir = dir.path().join(".loglayer").join("converted");
        let record = convert_log_file_snapshot(
            &path,
            &snapshot,
            Some("utf-8"),
            "extract-printable-strings-v1",
            &outdir,
            None,
        )
        .unwrap();
        let output = std::fs::read(&record.output_path).unwrap();
        assert_eq!(output, b"abcdef\naa\tbb\n    \nwxyz\n");
        assert_eq!(record.replacements.get("extractedStrings"), Some(&4));
    }

    #[test]
    fn manual_wrong_encoding_reports_mismatch() {
        let gbk = encoding_rs::GBK
            .encode("错误日志记录 中文内容 登录失败\n")
            .0
            .into_owned();
        let (_dir, path) = write_temp("gbk.log", &gbk);
        let result = inspect_log_file(&path, Some("utf-8"), None).unwrap();
        assert_eq!(result.status, "encoding_mismatch");
        assert!(!result.convertible);
        assert!(result.alternate_encodings.iter().any(|id| id == "gbk"));
        assert_eq!(result.recommended_encoding.as_deref(), Some("gbk"));
    }

    #[cfg(unix)]
    #[test]
    fn converted_metadata_does_not_follow_symlink_record() {
        use std::os::unix::fs::symlink;
        let dir = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let derived = dir.path().join("converted-1-symlink.log");
        std::fs::write(&derived, b"ok\n").unwrap();
        let secret = outside.path().join("secret-record.json");
        let record = serde_json::json!({
            "schemaVersion": CONVERSION_SCHEMA_VERSION,
            "sourcePath": "/secret/source.log",
            "outputPath": derived.to_string_lossy(),
            "createdAt": 123,
            "encoding": "utf-8",
            "recordPath": secret.to_string_lossy(),
        });
        std::fs::write(&secret, record.to_string()).unwrap();
        symlink(&secret, format!("{}.json", derived.to_string_lossy())).unwrap();
        assert!(
            converted_metadata_for(&derived).is_none(),
            "派生文件旁的转换记录若为符号链接不得跟随读取外部 JSON"
        );
    }

    #[test]
    fn conversion_append_is_truncated_to_confirmed_cutoff() {
        let original = b"2026 ERROR bad \x81\n2026 INFO ok\n";
        let (_dir, path) = write_temp("append.log", original);
        let inspection = inspect_log_file(&path, Some("utf-8"), None).unwrap();
        let snapshot = inspection.snapshot.clone().unwrap();
        {
            let mut file = OpenOptions::new().append(true).open(&path).unwrap();
            file.write_all(b"2026 LATE appended line\n").unwrap();
        }
        let outdir = _dir.path().join(".loglayer").join("converted");
        let record = convert_log_file_snapshot(
            &path,
            &snapshot,
            Some("utf-8"),
            DEFAULT_POLICY_ID,
            &outdir,
            None,
        )
        .unwrap();
        let output = std::fs::read(&record.output_path).unwrap();
        assert_eq!(output, b"2026 ERROR bad \xef\xbf\xbd\n2026 INFO ok\n");
        assert!(!output.windows(4).any(|w| w == b"LATE"));
        assert!(std::fs::read(&path).unwrap().ends_with(b"2026 LATE appended line\n"));
    }

    #[test]
    fn conversion_rejects_changed_source_and_cancel_cleans_up() {
        let original = b"2026 ERROR bad \x81\n2026 INFO ok\n";
        let (dir, path) = write_temp("change.log", original);
        let inspection = inspect_log_file(&path, Some("utf-8"), None).unwrap();
        let snapshot = inspection.snapshot.clone().unwrap();
        std::fs::write(&path, original.iter().map(|b| if *b == b'E' { b'F' } else { *b }).collect::<Vec<_>>()).unwrap();
        let outdir = dir.path().join(".loglayer").join("converted");
        let error = convert_log_file_snapshot(
            &path,
            &snapshot,
            Some("utf-8"),
            DEFAULT_POLICY_ID,
            &outdir,
            None,
        )
        .unwrap_err();
        assert!(matches!(error, ConversionError::SourceChanged(_)));
        assert!(!outdir.exists() || std::fs::read_dir(&outdir).unwrap().next().is_none());

        let (dir2, path2) = write_temp("cancel.log", b"ERROR bad \x81\n".repeat(20).as_slice());
        let info = inspect_log_file(&path2, Some("utf-8"), None).unwrap();
        let snapshot2 = info.snapshot.clone().unwrap();
        let outdir2 = dir2.path().join(".loglayer").join("converted");
        let error = convert_log_file_snapshot(
            &path2,
            &snapshot2,
            Some("utf-8"),
            DEFAULT_POLICY_ID,
            &outdir2,
            Some(&|| true),
        )
        .unwrap_err();
        assert!(matches!(error, ConversionError::Cancelled));
        assert!(!outdir2.exists() || std::fs::read_dir(&outdir2).unwrap().next().is_none());
    }

    #[test]
    fn conversion_detects_in_place_source_change_during_streaming() {
        // 初始哈希预检通过后、流式转换读取前原地改写同长度内容：必须检测为 SourceChanged。
        let (dir, path) = write_temp("race.log", b"2026 ERROR bad \x81\n2026 INFO ok\n");
        let inspection = inspect_log_file(&path, Some("utf-8"), None).unwrap();
        let snapshot = inspection.snapshot.clone().unwrap();
        let fired = std::sync::atomic::AtomicBool::new(false);
        let check_path = path.clone();
        let mutate = move || {
            if !fired.swap(true, std::sync::atomic::Ordering::SeqCst) {
                let mut bytes = std::fs::read(&check_path).unwrap();
                bytes[0] = b'F';
                std::fs::write(&check_path, bytes).unwrap();
            }
            false
        };
        let outdir = dir.path().join(".loglayer").join("converted");
        let error = convert_log_file_snapshot(
            &path,
            &snapshot,
            Some("utf-8"),
            DEFAULT_POLICY_ID,
            &outdir,
            Some(&mutate as &dyn Fn() -> bool),
        )
        .unwrap_err();
        assert!(
            matches!(error, ConversionError::SourceChanged(_)),
            "转换期间源前缀内容变化必须拒绝发布: {error:?}"
        );
        assert!(!outdir.exists() || std::fs::read_dir(&outdir).unwrap().next().is_none());
    }

    #[test]
    fn converted_metadata_reads_valid_record_and_rejects_tampered() {
        let (dir, path) = write_temp("meta.log", b"ERROR bad \x81\x00\n");
        let inspection = inspect_log_file(&path, Some("utf-8"), None).unwrap();
        let outdir = dir.path().join(".loglayer").join("converted");
        let record = convert_log_file_snapshot(
            &path,
            &inspection.snapshot.unwrap(),
            Some("utf-8"),
            DEFAULT_POLICY_ID,
            &outdir,
            None,
        )
        .unwrap();
        let metadata = converted_metadata_for(Path::new(&record.output_path)).unwrap();
        assert_eq!(metadata.source_path, std::fs::canonicalize(&path).unwrap().to_string_lossy());
        assert_eq!(metadata.policy_id.as_deref(), Some(DEFAULT_POLICY_ID));
        assert_eq!(metadata.replacements.get("total"), Some(&2));

        let tampered = dir.path().join("tampered.log");
        std::fs::write(&tampered, b"ok\n").unwrap();
        let mut record_value: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&record.record_path).unwrap()).unwrap();
        record_value["schemaVersion"] = serde_json::json!(99);
        record_value["outputPath"] = serde_json::json!(tampered.to_string_lossy());
        std::fs::write(format!("{}.json", tampered.to_string_lossy()), record_value.to_string()).unwrap();
        assert!(converted_metadata_for(&tampered).is_none());
    }

    #[test]
    fn streaming_output_matches_preview_and_is_strict_utf8() {
        let data = b"\xef\xbb\xbf2026 ERROR \x81 bad\x00line\r\n";
        let (dir, path) = write_temp("preview.log", data);
        let inspection = inspect_log_file(&path, None, None).unwrap();
        let record = convert_log_file_snapshot(
            &path,
            &inspection.snapshot.as_ref().unwrap(),
            Some(&inspection.encoding),
            DEFAULT_POLICY_ID,
            &dir.path().join("out"),
            None,
        )
        .unwrap();
        let output = std::fs::read(&record.output_path).unwrap();
        assert!(!output.starts_with(b"\xef\xbb\xbf"));
        let text = String::from_utf8(output.clone()).unwrap();
        assert_eq!(text, "2026 ERROR \u{FFFD} bad\u{2400}line\r\n");
        assert!(!output.contains(&0));
        assert_eq!(record.replacements.get("invalidBytes"), Some(&1));
        assert_eq!(record.replacements.get("nulCount"), Some(&1));
    }

    fn scan_chunks(data: &[u8], encoding: &str, pattern: &[usize]) -> (ScanOutcome, Vec<u8>) {
        let mut output = Vec::new();
        let mut scanner = StreamScanner::new(encoding, Some(&mut output), None).unwrap();
        let mut pos = 0usize;
        let mut step = 0usize;
        while pos < data.len() {
            let size = pattern[step % pattern.len()].max(1);
            let end = (pos + size).min(data.len());
            scanner.feed(&data[pos..end], false).unwrap();
            pos = end;
            step += 1;
        }
        let outcome = scanner.finish().unwrap();
        (outcome, output)
    }

    fn assert_stream_matches_whole(name: &str, data: &[u8], encoding: &str, compare_samples: bool) {
        let mut whole_output = Vec::new();
        let whole = scan_with_encoding(data, encoding, None, Some(&mut whole_output)).unwrap();
        for pattern in [vec![1usize], vec![2], vec![3, 5, 1, 7], vec![4096, 1, 3], vec![65536]] {
            let (chunked, chunked_output) = scan_chunks(data, encoding, &pattern);
            assert_eq!(
                chunked.invalid_bytes, whole.invalid_bytes,
                "{name} pattern {pattern:?} invalid_bytes"
            );
            assert_eq!(chunked.nul_count, whole.nul_count, "{name} {pattern:?} nul_count");
            assert_eq!(
                chunked.max_invalid_span, whole.max_invalid_span,
                "{name} {pattern:?} max_invalid_span"
            );
            assert_eq!(chunked.total_chars, whole.total_chars, "{name} {pattern:?} total_chars");
            assert_eq!(
                chunked.control_count, whole.control_count,
                "{name} {pattern:?} control_count"
            );
            assert_eq!(chunked.preview, whole.preview, "{name} {pattern:?} preview");
            assert_eq!(
                chunked.preview_truncated, whole.preview_truncated,
                "{name} {pattern:?} preview_truncated"
            );
            assert_eq!(chunked.output_bytes, whole.output_bytes, "{name} {pattern:?} output_bytes");
            assert_eq!(
                chunked.output_sha256, whole.output_sha256,
                "{name} {pattern:?} output_sha256"
            );
            assert_eq!(chunked_output, whole_output, "{name} {pattern:?} output");
            if compare_samples {
                assert_eq!(chunked.samples, whole.samples, "{name} {pattern:?} samples");
            } else {
                assert_eq!(
                    chunked.samples.len(),
                    whole.samples.len(),
                    "{name} {pattern:?} samples.len"
                );
            }
        }
    }

    #[test]
    fn max_invalid_span_tracks_longest_consecutive_invalid_run() {
        // 3 个连续非法字节 + 4 个连续非法字节 + 末尾截断的 2 字节序列 => 最长连续 4
        let data = b"ok \x81\x82\x83 end \x91\x92\x93\x94 stop \xE4\xB8\n";
        let outcome = scan_with_encoding(data, "utf-8", None, None).unwrap();
        assert_eq!(outcome.invalid_bytes, 9);
        assert_eq!(outcome.max_invalid_span, 4);

        // UTF-16LE：3 个连续孤立代理（各 2 字节）应累计为连续 6 字节
        let utf16 = [
            0x41u8, 0x00, 0x00, 0xD8, 0x00, 0xD8, 0x00, 0xD8, 0x42, 0x00,
        ];
        let outcome = scan_with_encoding(&utf16, "utf-16-le", None, None).unwrap();
        assert_eq!(outcome.invalid_bytes, 6);
        assert_eq!(outcome.max_invalid_span, 6);
    }

    #[test]
    fn streaming_chunk_boundaries_match_whole_scan_for_all_encodings() {
        // UTF-8：BOM、中文、emoji、NUL、连续/孤立非法字节与末尾截断多字节序列
        let mut utf8 = Vec::new();
        utf8.extend_from_slice(b"\xEF\xBB\xBF");
        for _ in 0..17 {
            utf8.extend_from_slice("2026 中文日志 😀\n".as_bytes());
        }
        utf8.extend_from_slice(b"\x81\x82\x00");
        utf8.extend_from_slice("日志内容\n".as_bytes());
        utf8.extend_from_slice(&[0xE4, 0xB8]);
        assert_stream_matches_whole("utf-8", &utf8, "utf-8", true);

        // UTF-16LE（BOM）+ 代理对 / NUL / 孤立代理 / 尾部奇数字节
        let mut utf16le = vec![0xFF, 0xFE];
        for unit in "日志 😀 ok\n".encode_utf16() {
            utf16le.extend_from_slice(&unit.to_le_bytes());
        }
        utf16le.extend_from_slice(&0u16.to_le_bytes());
        utf16le.extend_from_slice(&0xD83Du16.to_le_bytes());
        utf16le.extend_from_slice(b"a\0");
        utf16le.extend_from_slice(&[0x41]);
        assert_stream_matches_whole("utf-16-le", &utf16le, "utf-16-le", true);

        // UTF-16BE（无 BOM）含孤立低代理
        let mut utf16be = Vec::new();
        for unit in "中文 line 😀\n".encode_utf16() {
            utf16be.extend_from_slice(&unit.to_be_bytes());
        }
        utf16be.extend_from_slice(&0xDC00u16.to_be_bytes());
        assert_stream_matches_whole("utf-16-be", &utf16be, "utf-16-be", true);

        // windows-1252（单字节）含 NUL 与高位字节
        let mut win = Vec::new();
        for _ in 0..9 {
            win.extend_from_slice(b"caf\xe9 log line\r\n");
        }
        win.extend_from_slice(b"\x00\x80\xff");
        assert_stream_matches_whole("windows-1252", &win, "windows-1252", true);

        // GBK：合法中文 + 非法首字节 + 后续中文
        let mut gbk = encoding_rs::GBK.encode("错误日志 中文内容 登录失败\n").0.into_owned();
        gbk.extend_from_slice(b"\x81");
        let more = encoding_rs::GBK.encode("继续正常日志 第二行\n").0.into_owned();
        gbk.extend_from_slice(&more);
        assert_stream_matches_whole("gbk", &gbk, "gbk", false);
    }

    #[test]
    fn conversion_succeeds_when_multibyte_output_crosses_verify_chunk_boundary() {
        // 前 65535 字节 ASCII，随后中文字符的第一个字节落在 verify_derived_output 的 64KiB 读取块末尾。
        let mut data = vec![b'a'; 65535];
        data.extend_from_slice("中\n".as_bytes());
        let (dir, path) = write_temp("boundary.log", &data);
        let inspection = inspect_log_file(&path, Some("utf-8"), None).unwrap();
        assert_eq!(inspection.status, "valid");
        let record = convert_log_file_snapshot(
            &path,
            inspection.snapshot.as_ref().unwrap(),
            Some("utf-8"),
            DEFAULT_POLICY_ID,
            &dir.path().join("out"),
            None,
        )
        .unwrap();
        assert_eq!(record.output_bytes, data.len() as u64);
        let output = std::fs::read(&record.output_path).unwrap();
        assert_eq!(output, data);

        // 真实非法日志路径：替换字符 U+FFFD（3 字节）跨过同一 64KiB 校验边界。
        let mut invalid = vec![b'a'; 65535];
        invalid.extend_from_slice(b"\x81\x00\n");
        let (dir2, path2) = write_temp("boundary-invalid.log", &invalid);
        let inspection2 = inspect_log_file(&path2, Some("utf-8"), None).unwrap();
        assert_eq!(inspection2.status, "invalid_text");
        let record2 = convert_log_file_snapshot(
            &path2,
            inspection2.snapshot.as_ref().unwrap(),
            Some("utf-8"),
            DEFAULT_POLICY_ID,
            &dir2.path().join("out"),
            None,
        )
        .unwrap();
        let output2 = std::fs::read(&record2.output_path).unwrap();
        assert_eq!(&output2[65535..65538], "\u{FFFD}".as_bytes());
        assert_eq!(
            &output2[65538..65541],
            "\u{2400}".as_bytes(),
            "NUL 应替换为 U+2400 并紧随替换字符"
        );
        assert_eq!(record2.replacements.get("invalidBytes"), Some(&1));
        assert_eq!(record2.replacements.get("nulCount"), Some(&1));
    }

    #[test]
    fn managed_conversion_cleanup_removes_stale_temps_and_orphans() {
        let dir = tempfile::tempdir().unwrap();
        let old_time = SystemTime::now() - Duration::from_secs(7200);
        let write_file = |name: &str, old: bool| -> PathBuf {
            let path = dir.path().join(name);
            std::fs::write(&path, b"x").unwrap();
            if old {
                let file = OpenOptions::new().write(true).open(&path).unwrap();
                file.set_times(
                    std::fs::FileTimes::new().set_modified(old_time),
                )
                .unwrap();
            }
            path
        };
        let stale_tmp = write_file(".tmp-stale.log", true);
        let fresh_tmp = write_file(".tmp-fresh.log", false);
        let orphan_derived = write_file("converted-1-old.log", true);
        let paired_derived = write_file("converted-2-pair.log", true);
        let paired_record = write_file("converted-2-pair.log.json", true);
        let orphan_record = write_file("converted-3-old.log.json", true);

        cleanup_conversion_dir(dir.path(), Duration::from_secs(3600));
        assert!(!stale_tmp.exists(), "陈旧 .tmp-* 应被清理");
        assert!(fresh_tmp.exists(), "未超龄的活动 .tmp-* 不应被清理");
        assert!(!orphan_derived.exists(), "无记录的孤立派生文件应被清理");
        assert!(paired_derived.exists() && paired_record.exists(), "成对记录/派生文件应保留");
        assert!(!orphan_record.exists(), "无派生文件的孤立记录应被清理");

        // max_age=0（启动清理语义）连新鲜临时文件也清理
        cleanup_conversion_dir(dir.path(), Duration::ZERO);
        assert!(!fresh_tmp.exists());

        // 工作区主目录在解析输出目录时同样清理陈旧临时文件
        let source_dir = tempfile::tempdir().unwrap();
        let source_path = source_dir.path().join("app.log");
        std::fs::write(&source_path, b"x").unwrap();
        let primary = source_dir.path().join(".loglayer").join("converted");
        std::fs::create_dir_all(&primary).unwrap();
        let stale_primary = primary.join(".tmp-workspace.log");
        std::fs::write(&stale_primary, b"x").unwrap();
        let file = OpenOptions::new().write(true).open(&stale_primary).unwrap();
        file.set_times(std::fs::FileTimes::new().set_modified(old_time))
            .unwrap();
        let resolved = resolve_conversion_output_dir(&source_path).unwrap();
        assert_eq!(
            std::fs::canonicalize(resolved).unwrap(),
            std::fs::canonicalize(&primary).unwrap()
        );
        assert!(!stale_primary.exists(), "工作区 .loglayer/converted 的陈旧临时文件应被清理");
    }

    #[cfg(unix)]
    #[test]
    fn fallback_conversion_dir_rejects_symlinked_temp_scope() {
        let temp_base = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let source_dir = tempfile::tempdir().unwrap();
        let source_path = source_dir.path().join("app.log");
        std::fs::write(&source_path, b"x").unwrap();
        // 让工作区 .loglayer 不可用，强制走回退目录。
        std::fs::write(source_dir.path().join(".loglayer"), b"blocked").unwrap();
        let scope = format!("loglayer-{}", fallback_user_scope());
        std::os::unix::fs::symlink(outside.path(), temp_base.path().join(scope)).unwrap();

        let result = resolve_conversion_output_dir_in(&source_path, temp_base.path());
        assert!(
            result.is_err(),
            "符号链接回退目录必须拒绝，不得写入外部目录: {result:?}"
        );
        assert_eq!(
            std::fs::read_dir(outside.path()).unwrap().count(),
            0,
            "不得在符号链接目标内创建 converted 目录或临时文件"
        );
    }

    #[test]
    fn ascii_fast_path_matches_generic_scan_outcome() {
        let part1: &[u8] = b"first line\twith tab\nsecond line\x0c form feed\nthird line\x1b esc";
        let part2: &[u8] = b" tail\n\x81 invalid\n";
        let mut scanner = StreamScanner::new("utf-8", None, None).unwrap();
        scanner.feed(part1, false).unwrap();
        scanner.feed(part2, false).unwrap();
        let fast = scanner.finish().unwrap();

        let mut data = Vec::new();
        data.extend_from_slice(part1);
        data.extend_from_slice(part2);
        let mut out = Vec::new();
        let reference = scan_with_encoding(&data, "utf-8", None, Some(&mut out)).unwrap();
        assert_eq!(fast.invalid_bytes, reference.invalid_bytes);
        assert_eq!(fast.nul_count, reference.nul_count);
        assert_eq!(fast.total_chars, reference.total_chars);
        assert_eq!(fast.control_count, reference.control_count);
        assert_eq!(fast.preview, reference.preview);
        assert_eq!(fast.preview_truncated, reference.preview_truncated);
        assert_eq!(fast.output_bytes, reference.output_bytes);
        assert_eq!(fast.samples, reference.samples);
        assert_eq!(fast.samples[0].line, 4, "换行计数需跨快路径分块延续");
    }

    #[test]
    fn streaming_production_chunk_boundary_splits_multibyte_sequences() {
        let mut data = vec![b'a'; STREAM_CHUNK_BYTES - 1];
        data.extend_from_slice("😀中文日志".as_bytes());
        data.extend_from_slice(&vec![b'b'; STREAM_CHUNK_BYTES + 3]);
        data.extend_from_slice(&[0xE4, 0xB8]);
        assert_stream_matches_whole("utf-8-1mib-boundary", &data, "utf-8", true);

        // GBK 双字节字符跨 1MiB 块边界
        let mut gbk = vec![b'x'; STREAM_CHUNK_BYTES - 1];
        gbk.extend_from_slice("中文错误日志".as_bytes());
        gbk.extend_from_slice(&vec![b'y'; STREAM_CHUNK_BYTES + 1]);
        assert_stream_matches_whole("gbk-1mib-boundary", &gbk, "gbk", false);
    }

    #[test]
    fn readonly_inspect_conversion_and_strings_never_build_line_index() {
        let data = b"ERROR bad \x81 line\x00\nINFO ok\n";
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("readonly.log");
        std::fs::write(&path, data).unwrap();

        crate::source::test_probe::reset();
        let inspection = inspect_log_file(&path, Some("utf-8"), None).unwrap();
        assert_eq!(inspection.status, "invalid_text");
        assert_eq!(
            crate::source::test_probe::count(),
            0,
            "inspect_log_file 不得构建打开路径索引观察者"
        );
        let snapshot = inspection.snapshot.clone().unwrap();

        for policy in [DEFAULT_POLICY_ID, EXTRACT_STRINGS_POLICY_ID] {
            crate::source::test_probe::reset();
            let outdir = dir.path().join(format!("out-{policy}"));
            convert_log_file_snapshot(
                &path,
                &snapshot,
                Some("utf-8"),
                policy,
                &outdir,
                None,
            )
            .unwrap();
            assert_eq!(
                crate::source::test_probe::count(),
                0,
                "转换/strings 路径不得构建打开路径索引观察者: {policy}"
            );
        }
    }

    #[test]
    fn file_identity_is_available_on_supported_platforms() {
        let (_dir, path) = write_temp("identity.log", b"hello\n");
        let meta = fs::metadata(&path).unwrap();
        let (device, inode) = file_identity(&meta);
        assert!(
            device != 0 || inode != 0,
            "file identity must be available on this platform (device={device}, inode={inode})"
        );
    }
}

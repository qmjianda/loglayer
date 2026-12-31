//! 本地不可变文件源、稀疏块行目录与有界行读取。

use crate::encoding::{self, EncodingSpec};
use crate::text_validation::{self, TextInspection, ValidationError};
use memchr::memchr;
use memmap2::{Mmap, MmapOptions};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

pub const BLOCK_BYTES: u64 = 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid encoding: {0}")]
    InvalidEncoding(String),
    #[error("invalid pattern: {0}")]
    InvalidPattern(String),
    #[error("invalid data: {0}")]
    InvalidData(String),
    #[error("cancelled")]
    Cancelled,
    #[error("append conflict: {0}")]
    AppendConflict(String),
    #[error("invalid log file")]
    InvalidLog(Box<crate::text_validation::TextInspection>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Checkpoint {
    pub offset: u64,
    pub line: u64,
}

#[derive(Debug, Clone)]
pub struct LineIndex {
    pub checkpoints: Vec<Checkpoint>,
    pub line_count: u64,
    pub bom_len: usize,
    pub line_break: &'static [u8],
    pub size: u64,
    pub next_checkpoint: u64,
}

fn find_break(data: &[u8], from: usize, lb: &[u8]) -> Option<usize> {
    if from >= data.len() {
        return None;
    }
    if lb.len() == 1 {
        return memchr(lb[0], &data[from..]).map(|p| from + p);
    }
    if lb.len() == 2 {
        // UTF-16 换行是两个字节的码元，必须按 2 字节对齐查找；
        // 否则相邻字符的高低字节可能拼出伪换行（如 BE `4E 00 0A 10` 中的 `00 0A`）。
        let mut pos = if from % 2 == 0 { from } else { from.saturating_add(1) };
        while pos + 1 < data.len() {
            if data[pos] == lb[0] && data[pos + 1] == lb[1] {
                return Some(pos);
            }
            pos += 2;
        }
        return None;
    }
    let first = lb[0];
    let mut pos = from;
    while pos < data.len() {
        let rel = memchr(first, &data[pos..])?;
        let at = pos + rel;
        if data[at..].starts_with(lb) {
            return Some(at);
        }
        pos = at + 1;
    }
    None
}

/// 稀疏行目录的增量构建状态机：`LineIndex::build` 与单趟校验观察者共用，
/// 保证 BOM/空文件/EOF 换行/检查点阈值追平语义只有一份实现。
#[derive(Debug)]
pub(crate) struct LineIndexBuilder {
    checkpoints: Vec<Checkpoint>,
    line_count: u64,
    bom_len: usize,
    line_break: &'static [u8],
    size: u64,
    next_checkpoint: u64,
    empty: bool,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct LineIndexBuilderSnapshot {
    checkpoint_len: usize,
    line_count: u64,
    next_checkpoint: u64,
}

impl LineIndexBuilder {
    pub(crate) fn new(size: u64, bom_len: usize, line_break: &'static [u8]) -> Self {
        let empty = bom_len as u64 >= size;
        let (checkpoints, next_checkpoint) = if empty {
            (Vec::new(), bom_len as u64 + BLOCK_BYTES)
        } else {
            (
                vec![Checkpoint { offset: bom_len as u64, line: 0 }],
                bom_len as u64 + BLOCK_BYTES,
            )
        };
        Self {
            checkpoints,
            line_count: 0,
            bom_len,
            line_break,
            size,
            next_checkpoint,
            empty,
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.empty
    }

    fn push_checkpoint(&mut self, next: u64, line: u64) {
        if next >= self.size {
            return;
        }
        if next >= self.next_checkpoint {
            self.checkpoints.push(Checkpoint { offset: next, line });
            while next >= self.next_checkpoint {
                self.next_checkpoint += BLOCK_BYTES;
            }
        }
    }

    /// 记录一个换行 break 位置（字节偏移）。
    pub(crate) fn on_newline(&mut self, break_pos: u64) {
        if self.empty {
            return;
        }
        self.line_count += 1;
        let next = break_pos + self.line_break.len() as u64;
        let line = self.line_count;
        self.push_checkpoint(next, line);
    }

    /// SSE2 块内换行掩码：仅当向量可能跨过检查点阈值时逐位枚举。
    /// 跨阈值换行的行号 = 向量前累计行数 + 该换行在掩码低位的置位数 + 1。
    pub(crate) fn on_newline_mask(&mut self, abs: u64, mask: u32) {
        if self.empty || mask == 0 {
            return;
        }
        let base_line = self.line_count;
        self.line_count += mask.count_ones() as u64;
        if abs.saturating_add(16) < self.next_checkpoint {
            return;
        }
        let mut bits = mask;
        while bits != 0 {
            let tz = bits.trailing_zeros();
            let before = (mask & ((1u32 << tz) - 1)).count_ones() as u64;
            let next = abs + tz as u64 + 1;
            let line = base_line + before + 1;
            self.push_checkpoint(next, line);
            bits &= bits - 1;
        }
    }

    pub(crate) fn state_snapshot(&self) -> LineIndexBuilderSnapshot {
        LineIndexBuilderSnapshot {
            checkpoint_len: self.checkpoints.len(),
            line_count: self.line_count,
            next_checkpoint: self.next_checkpoint,
        }
    }

    pub(crate) fn restore_state(&mut self, snapshot: LineIndexBuilderSnapshot) {
        self.checkpoints.truncate(snapshot.checkpoint_len);
        self.line_count = snapshot.line_count;
        self.next_checkpoint = snapshot.next_checkpoint;
    }

    pub(crate) fn finish(mut self, ended_with_break: bool) -> LineIndex {
        if self.empty {
            return LineIndex {
                checkpoints: Vec::new(),
                line_count: 0,
                bom_len: self.bom_len,
                line_break: self.line_break,
                size: self.size,
                next_checkpoint: self.next_checkpoint,
            };
        }
        if !ended_with_break {
            self.line_count += 1;
        }
        LineIndex {
            checkpoints: self.checkpoints,
            line_count: self.line_count,
            bom_len: self.bom_len,
            line_break: self.line_break,
            size: self.size,
            next_checkpoint: self.next_checkpoint,
        }
    }
}

impl LineIndex {
    pub fn build(data: &[u8], encoding: &str) -> Self {
        let sp = encoding::spec(encoding);
        let size = data.len() as u64;
        let bom_len = encoding::bom_length(data, sp.id);
        let mut builder = LineIndexBuilder::new(size, bom_len, sp.line_break);
        if builder.is_empty() {
            return builder.finish(false);
        }
        let skip = bom_len;
        if sp.line_break.len() == 1 {
            let needle = sp.line_break[0];
            for rel in memchr::memchr_iter(needle, &data[skip..]) {
                builder.on_newline((skip + rel) as u64);
            }
        } else {
            let mut pos = skip;
            loop {
                let Some(break_pos) = find_break(data, pos, sp.line_break) else {
                    break;
                };
                builder.on_newline(break_pos as u64);
                let next = break_pos + sp.line_break.len();
                if next >= data.len() {
                    break;
                }
                pos = next;
            }
        }
        builder.finish(data.ends_with(sp.line_break))
    }

    /// 追加更新稀疏目录：只扫描旧末尾之后的新字节，保持检查点/行数语义与全量构建一致。
    pub fn extend(old: &LineIndex, old_data: &[u8], new_data: &[u8], encoding: &str) -> Self {
        if old.size == 0 {
            return Self::build(new_data, encoding);
        }
        if new_data.len() as u64 <= old.size {
            return Self::build(new_data, encoding);
        }
        let sp = encoding::spec(encoding);
        let lb = sp.line_break;
        let bom_len = old.bom_len;
        let old_size = old.size as usize;
        debug_assert!(old_data.len() >= old_size && old_data[..old_size] == new_data[..old_size]);
        let mut checkpoints = old.checkpoints.clone();
        let mut next_cp = old.next_checkpoint;
        let mut line_count = old.line_count;
        let mut pos = old_size;
        let len = new_data.len();

        fn maybe_checkpoint(
            checkpoints: &mut Vec<Checkpoint>,
            next_cp: &mut u64,
            offset: usize,
            line: u64,
        ) {
            if checkpoints.is_empty() {
                checkpoints.push(Checkpoint { offset: offset as u64, line });
                while offset as u64 >= *next_cp {
                    *next_cp += BLOCK_BYTES;
                }
                return;
            }
            if offset as u64 >= *next_cp {
                checkpoints.push(Checkpoint { offset: offset as u64, line });
                while offset as u64 >= *next_cp {
                    *next_cp += BLOCK_BYTES;
                }
            }
        }

        let old_ended_break = old_data[..old_size].ends_with(lb);
        let existing_open = !old_ended_break && old.line_count > 0;
        if pos < len && !existing_open {
            maybe_checkpoint(&mut checkpoints, &mut next_cp, pos, line_count);
            line_count += 1;
        }
        while pos < len {
            let Some(break_pos) = find_break(new_data, pos, lb) else {
                break;
            };
            pos = break_pos + lb.len();
            if pos < len {
                maybe_checkpoint(&mut checkpoints, &mut next_cp, pos, line_count);
                line_count += 1;
            }
        }
        let _ = bom_len;
        Self {
            checkpoints,
            line_count,
            bom_len,
            line_break: old.line_break,
            size: new_data.len() as u64,
            next_checkpoint: next_cp,
        }
    }

    /// 找到物理行号的起始偏移与其行号；越界返回 None。
    pub fn locate(&self, data: &[u8], line: u64) -> Option<usize> {
        if line >= self.line_count {
            return None;
        }
        let idx = match self.checkpoints.binary_search_by_key(&line, |c| c.line) {
            Ok(i) => i,
            Err(0) => return None,
            Err(i) => i - 1,
        };
        let cp = self.checkpoints[idx];
        let mut offset = cp.offset as usize;
        let mut current = cp.line;
        while current < line {
            let rel = find_break(data, offset, self.line_break)?;
            offset = rel + self.line_break.len();
            current += 1;
        }
        if offset >= data.len() {
            None
        } else {
            Some(offset)
        }
    }

    pub fn line_slice<'a>(&self, data: &'a [u8], line: u64) -> Option<&'a [u8]> {
        let start = self.locate(data, line)?;
        let end = match find_break(data, start, self.line_break) {
            Some(pos) => pos,
            None => data.len(),
        };
        Some(&data[start..end])
    }

    /// 物理行号的字节范围（不含换行符）；越界返回 None。
    pub fn line_byte_range(&self, data: &[u8], line: u64) -> Option<(u64, u64)> {
        let start = self.locate(data, line)?;
        let end = match find_break(data, start, self.line_break) {
            Some(pos) => pos,
            None => data.len(),
        };
        Some((start as u64, end as u64))
    }

    /// 字节偏移对应的物理行号（用于内容锚点重定位后换算行号）。
    pub fn line_of_offset(&self, data: &[u8], offset: usize) -> Option<u64> {
        if self.line_count == 0 || offset > data.len() || self.checkpoints.is_empty() {
            return None;
        }
        let idx = match self.checkpoints.binary_search_by_key(&(offset as u64), |cp| cp.offset) {
            Ok(index) => index,
            Err(0) => return None,
            Err(index) => index - 1,
        };
        let checkpoint = self.checkpoints[idx];
        let mut pos = checkpoint.offset as usize;
        let mut line = checkpoint.line;
        while pos < offset && line < self.line_count {
            let Some(rel) = find_break(data, pos, self.line_break) else {
                break;
            };
            let next = rel + self.line_break.len();
            if next > offset {
                break;
            }
            pos = next;
            line += 1;
        }
        if line < self.line_count {
            Some(line)
        } else {
            None
        }
    }
}

pub struct RawLineIter<'a> {
    data: &'a [u8],
    pos: usize,
    line: u64,
    line_break: &'static [u8],
}

impl<'a> RawLineIter<'a> {
    pub fn from_start(index: &LineIndex, data: &'a [u8]) -> Self {
        if index.line_count == 0 {
            Self { data, pos: data.len(), line: 0, line_break: index.line_break }
        } else {
            Self { data, pos: index.bom_len, line: 0, line_break: index.line_break }
        }
    }

    /// 轻量扫描用构造器：与 `from_start` 共享同一行切分推进逻辑与空/仅 BOM 语义。
    fn from_scan(data: &'a [u8], bom_len: usize, line_break: &'static [u8]) -> Self {
        if bom_len >= data.len() {
            Self { data, pos: data.len(), line: 0, line_break }
        } else {
            Self { data, pos: bom_len, line: 0, line_break }
        }
    }

    pub fn from_line(index: &LineIndex, data: &'a [u8], line: u64) -> Option<Self> {
        let pos = index.locate(data, line)?;
        Some(Self { data, pos, line, line_break: index.line_break })
    }

    pub fn from_chunk(data: &'a [u8], line_start: u64, line_break: &'static [u8]) -> Self {
        let pos = if data.is_empty() { 0 } else { 0 };
        Self { data, pos, line: line_start, line_break }
    }
}

impl<'a> Iterator for RawLineIter<'a> {
    type Item = (u64, &'a [u8]);

    fn next(&mut self) -> Option<Self::Item> {
        if self.pos >= self.data.len() {
            return None;
        }
        let start = self.pos;
        let end = match find_break(self.data, start, self.line_break) {
            Some(pos) => {
                self.pos = pos + self.line_break.len();
                pos
            }
            None => {
                self.pos = self.data.len();
                self.data.len()
            }
        };
        let line = self.line;
        self.line += 1;
        Some((line, &self.data[start..end]))
    }
}

/// 合法物理行所属检查点块下标；空源/仅 BOM/越界返回 None。
fn checkpoint_block_index(index: &LineIndex, line: u64) -> Option<usize> {
    if line >= index.line_count || index.checkpoints.is_empty() {
        return None;
    }
    let count = index.checkpoints.partition_point(|cp| cp.line <= line);
    count.checked_sub(1)
}

#[cfg(test)]
mod cursor_probe {
    use std::cell::Cell;

    thread_local! {
        static JUMPS: Cell<usize> = const { Cell::new(0) };
        static ADVANCES: Cell<usize> = const { Cell::new(0) };
        static DECODES: Cell<usize> = const { Cell::new(0) };
    }

    pub(super) fn reset() {
        JUMPS.with(|c| c.set(0));
        ADVANCES.with(|c| c.set(0));
        DECODES.with(|c| c.set(0));
    }

    pub(super) fn snapshot() -> (usize, usize, usize) {
        (
            JUMPS.with(|c| c.get()),
            ADVANCES.with(|c| c.get()),
            DECODES.with(|c| c.get()),
        )
    }

    pub(super) fn record_jump() {
        JUMPS.with(|c| c.set(c.get() + 1));
    }

    pub(super) fn record_advance() {
        ADVANCES.with(|c| c.set(c.get() + 1));
    }

    pub(super) fn record_decode() {
        DECODES.with(|c| c.set(c.get() + 1));
    }
}

/// 升序/乱序物理行批量读取的内部游标：同一检查点块内顺序推进，跨块时
/// 通过 `RawLineIter::from_line` 从目标最近检查点重新定位，避免重复重扫前缀或线性跨块扫描。
struct SortedLineCursor<'a> {
    source: &'a SourceFile,
    iter: Option<RawLineIter<'a>>,
    next_line: u64,
    block: usize,
}

impl<'a> SortedLineCursor<'a> {
    fn new(source: &'a SourceFile) -> Self {
        Self {
            source,
            iter: None,
            next_line: 0,
            block: 0,
        }
    }

    fn read_line(&mut self, target: u64) -> Option<String> {
        if target >= self.source.line_count() {
            return None;
        }
        let Some(target_block) = checkpoint_block_index(&self.source.index, target) else {
            return None;
        };
        let can_advance = self.iter.is_some()
            && self.block == target_block
            && self.next_line <= target;
        if can_advance {
            while self.next_line < target {
                let advanced = match self.iter.as_mut() {
                    Some(iter) => match iter.next() {
                        Some((line, _)) if line == self.next_line => true,
                        _ => false,
                    },
                    None => false,
                };
                if !advanced {
                    self.iter = None;
                    break;
                }
                self.next_line += 1;
                #[cfg(test)]
                cursor_probe::record_advance();
            }
        }
        if self.iter.is_none() {
            #[cfg(test)]
            cursor_probe::record_jump();
            self.iter = RawLineIter::from_line(&self.source.index, self.source.data(), target);
            if self.iter.is_none() {
                return None;
            }
            self.next_line = target;
            self.block = target_block;
        } else if self.block != target_block || self.next_line != target {
            // 顺序推进只可能在同块且 next_line == target 时到达这里；
            // 其他情况防御性回退到跳转，保证起点与目标行严格对齐。
            #[cfg(test)]
            cursor_probe::record_jump();
            self.iter = RawLineIter::from_line(&self.source.index, self.source.data(), target);
            if self.iter.is_none() {
                return None;
            }
            self.next_line = target;
            self.block = target_block;
        }
        let decoded = match self.iter.as_mut().and_then(|iter| iter.next()) {
            Some((line, bytes)) if line == target => {
                #[cfg(test)]
                cursor_probe::record_decode();
                Some(self.source.decode_line(bytes))
            }
            _ => None,
        };
        if decoded.is_none() {
            self.iter = None;
        } else {
            self.next_line = target.saturating_add(1);
            self.block = target_block;
        }
        decoded
    }
}

pub struct ChunkRange<'a> {
    pub line_start: u64,
    pub line_end: u64,
    pub bytes: &'a [u8],
}

enum Backing {
    Mmap(Arc<Mmap>),
    Memory(Arc<Vec<u8>>),
    Empty,
}

/// 校验前缀字节的内容指纹是否与既有记录一致；增量追加与全量重开共用同一前缀防线，
/// 避免小于增量阈值的文件绕过改写校验。
fn content_prefix_matches(data: &[u8], prefix_len: usize, expected: &str) -> bool {
    prefix_len <= data.len() && content_fingerprint(&data[..prefix_len]) == expected
}

/// 源内容采样指纹：≤512KiB 全量哈希；大文件取首尾 16KiB + 均匀 32 个 16KiB 窗口。
/// 用于在跨版本增量追加前确认旧前缀未被原地改写（同 inode copytruncate 等）。
pub(crate) fn content_fingerprint(data: &[u8]) -> String {
    use crate::sha256::Sha256;
    let mut hasher = Sha256::new();
    let len = data.len();
    if len <= 512 * 1024 {
        hasher.update(data);
    } else {
        let window = 16 * 1024;
        hasher.update(&data[..window]);
        hasher.update(&data[len - window..]);
        let slots = 32usize;
        for slot in 1..slots {
            let center = len * slot / slots;
            let start = center
                .saturating_sub(window / 2)
                .min(len.saturating_sub(window));
            hasher.update(&data[start..start + window]);
        }
    }
    hasher.finalize_hex()
}

/// 与 `content_fingerprint` 采样策略一致的文件级指纹（不映射/不整读大文件）：
/// ≤512KiB 全量哈希；更大文件按头尾 + 32 个均匀窗口采样。供派生缓存（如 gzip 解压缓存）
/// 判断源内容是否发生变化，避免只依赖 mtime/size 导致同大小同 mtime 改写命中陈旧缓存；
/// 同时供导出一致性校验等需要“打开时内容 = 当前磁盘内容”的快照基线复用。
pub fn file_content_fingerprint(path: &Path) -> std::io::Result<String> {
    use crate::sha256::Sha256;
    use std::io::{Read, Seek, SeekFrom};
    let mut file = File::open(path)?;
    let len = file.metadata()?.len() as usize;
    if len <= 512 * 1024 {
        let mut data = Vec::with_capacity(len);
        file.read_to_end(&mut data)?;
        return Ok(content_fingerprint(&data));
    }
    let window = 16 * 1024;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; window];
    let mut read_window = |file: &mut File, offset: usize| -> std::io::Result<()> {
        file.seek(SeekFrom::Start(offset as u64))?;
        file.read_exact(&mut buf)?;
        hasher.update(&buf);
        Ok(())
    };
    read_window(&mut file, 0)?;
    read_window(&mut file, len - window)?;
    let slots = 32usize;
    for slot in 1..slots {
        let center = len * slot / slots;
        let start = center
            .saturating_sub(window / 2)
            .min(len.saturating_sub(window));
        read_window(&mut file, start)?;
    }
    Ok(hasher.finalize_hex())
}

/// 工作区搜索等只需逐行扫描的场景使用的轻量源：
/// 只做 mmap、同采样编码检测与 `bom_length`，不构建稀疏行目录、不计算内容指纹。
pub struct ScanSource {
    mmap: Option<Mmap>,
    encoding: String,
    line_break: &'static [u8],
    bom_len: usize,
}

impl ScanSource {
    pub fn open(path: &Path) -> Result<Self, CoreError> {
        let file = File::open(path)?;
        let size = file.metadata()?.len();
        let mmap = if size > 0 {
            Some(unsafe { MmapOptions::new().map(&file)? })
        } else {
            None
        };
        let data: &[u8] = mmap.as_ref().map(|m| &m[..]).unwrap_or(&[]);
        let sample_len = (size as usize).min(65536);
        let detection = encoding::resolve_encoding(None, &data[..sample_len])
            .map_err(CoreError::InvalidEncoding)?;
        let sp = encoding::spec(&detection.encoding);
        let bom_len = encoding::bom_length(data, sp.id);
        Ok(Self {
            mmap,
            encoding: detection.encoding,
            line_break: sp.line_break,
            bom_len,
        })
    }

    pub fn encoding(&self) -> &str {
        &self.encoding
    }

    pub fn is_single_byte_line_break(&self) -> bool {
        self.line_break.len() == 1
    }

    pub fn data(&self) -> &[u8] {
        self.mmap.as_ref().map(|m| &m[..]).unwrap_or(&[])
    }

    pub fn raw_lines(&self) -> RawLineIter<'_> {
        RawLineIter::from_scan(self.data(), self.bom_len, self.line_break)
    }

    pub fn decode_line(&self, bytes: &[u8]) -> String {
        encoding::decode_bytes(
            encoding::trim_line_cr(bytes, &self.encoding),
            &self.encoding,
        )
    }
}

/// 不可变源版本：mmap/内存字节 + 编码 + 稀疏块行目录。
pub struct SourceFile {
    pub path: PathBuf,
    pub source_path: PathBuf,
    pub compressed: bool,
    /// 当前视图字节数（cutoff 视图时不超过 backing 长度）。
    pub size: u64,
    pub encoding: String,
    pub encoding_label: String,
    pub encoding_source: String,
    backing: Backing,
    pub index: LineIndex,
    pub generation: u64,
    /// 打开时记录的内容采样指纹（用于增量追加前校验旧前缀未被原地改写）。
    content_fingerprint: String,
    /// 全文件最大可解析时间戳缓存（`RELATIVE_TIME_FILTER anchor=latest` 复用，随版本重建/增量延续）。
    latest_timestamp: OnceLock<Option<chrono::NaiveDateTime>>,
    /// 绑定的截止字节偏移；Some 时忽略该偏移之后的追加内容。
    pub cutoff_bytes: Option<u64>,
}

/// 宿主无关字节源抽象：本地文件、内存测试源或未来授权日志源实现该接口。
pub trait SourceProvider {
    /// 显示名称（不得强制为宿主绝对路径）。
    fn name(&self) -> &str;
    /// 读取当前源字节内容（核心负责索引/编码/版本视图）。
    fn bytes(&self) -> Result<Vec<u8>, CoreError>;
}

/// 内存字节源适配器：核心与测试无需文件系统即可运行。
pub struct MemorySourceProvider {
    name: String,
    bytes: Vec<u8>,
}

impl MemorySourceProvider {
    pub fn new(name: impl Into<String>, bytes: Vec<u8>) -> Self {
        Self {
            name: name.into(),
            bytes,
        }
    }
}

impl SourceProvider for MemorySourceProvider {
    fn name(&self) -> &str {
        &self.name
    }

    fn bytes(&self) -> Result<Vec<u8>, CoreError> {
        Ok(self.bytes.clone())
    }
}

/// 本地文件字节源适配器（读入字节后复用同一索引/查询语义）。
pub struct FileSourceProvider {
    name: String,
    path: PathBuf,
}

impl FileSourceProvider {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_else(|| "file".to_string());
        Self { name, path }
    }
}

impl SourceProvider for FileSourceProvider {
    fn name(&self) -> &str {
        &self.name
    }

    fn bytes(&self) -> Result<Vec<u8>, CoreError> {
        Ok(std::fs::read(&self.path)?)
    }
}

pub struct ValidatedSource {
    pub inspection: TextInspection,
    pub source: SourceFile,
}

fn validation_error_to_core(error: ValidationError) -> CoreError {
    match error {
        ValidationError::Io(err) => CoreError::Io(err),
        ValidationError::Cancelled => CoreError::Cancelled,
        ValidationError::UnsupportedEncoding(message) => CoreError::InvalidEncoding(message),
    }
}

/// 扫描行计数抽象：生产构建使用零大小空计数器（编译期内联为空），测试构建可累计真实解码/解析行数。
trait LatestScanCounter: Send + Default {
    fn add(&mut self, lines: u64);
    fn total(&self) -> u64;
}

#[cfg(not(test))]
struct NoLatestScanCounter;

#[cfg(not(test))]
impl Default for NoLatestScanCounter {
    fn default() -> Self {
        Self
    }
}

#[cfg(not(test))]
impl LatestScanCounter for NoLatestScanCounter {
    #[inline(always)]
    fn add(&mut self, _lines: u64) {}

    #[inline(always)]
    fn total(&self) -> u64 {
        0
    }
}

#[cfg(test)]
#[derive(Default)]
struct TestLatestScanCounter {
    lines: u64,
}

#[cfg(test)]
impl LatestScanCounter for TestLatestScanCounter {
    fn add(&mut self, lines: u64) {
        self.lines += lines;
    }

    fn total(&self) -> u64 {
        self.lines
    }
}

fn merge_latest_scan<C: LatestScanCounter>(
    a: (Option<chrono::NaiveDateTime>, C),
    b: (Option<chrono::NaiveDateTime>, C),
) -> (Option<chrono::NaiveDateTime>, C) {
    let (a_ts, mut a_counter) = a;
    let (b_ts, b_counter) = b;
    a_counter.add(b_counter.total());
    let latest = match (a_ts, b_ts) {
        (Some(x), Some(y)) => Some(if x > y { x } else { y }),
        (Some(x), None) | (None, Some(x)) => Some(x),
        (None, None) => None,
    };
    (latest, a_counter)
}

#[cfg(test)]
pub(crate) mod latest_scan_probe {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};

    #[derive(Default)]
    struct Entry {
        init_calls: usize,
        last_scan: Option<(u64, u64)>,
    }

    static ENTRIES: OnceLock<Mutex<HashMap<usize, Entry>>> = OnceLock::new();

    fn with_entry<R>(ptr: usize, f: impl FnOnce(&mut Entry) -> R) -> R {
        let mut guard = ENTRIES
            .get_or_init(|| Mutex::new(HashMap::new()))
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let entry = guard.entry(ptr).or_default();
        f(entry)
    }

    pub(crate) fn reset(ptr: usize) {
        let mut guard = ENTRIES
            .get_or_init(|| Mutex::new(HashMap::new()))
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.remove(&ptr);
    }

    pub(crate) fn record_init(ptr: usize) {
        with_entry(ptr, |entry| entry.init_calls += 1);
    }

    pub(crate) fn init_calls(ptr: usize) -> usize {
        with_entry(ptr, |entry| entry.init_calls)
    }

    pub(crate) fn record_scan(ptr: usize, from_line: u64, lines: u64) {
        with_entry(ptr, |entry| entry.last_scan = Some((from_line, lines)));
    }

    pub(crate) fn last_scan(ptr: usize) -> Option<(u64, u64)> {
        with_entry(ptr, |entry| entry.last_scan)
    }
}

#[cfg(test)]
pub(crate) mod test_probe {
    use std::cell::Cell;

    thread_local! {
        static OPEN_INDEX_BUILDERS: Cell<usize> = const { Cell::new(0) };
    }

    pub(crate) fn reset() {
        OPEN_INDEX_BUILDERS.with(|count| count.set(0));
    }

    pub(crate) fn count() -> usize {
        OPEN_INDEX_BUILDERS.with(|count| count.get())
    }

    pub(crate) fn record_open_index_builder() {
        OPEN_INDEX_BUILDERS.with(|count| count.set(count.get() + 1));
    }
}

impl SourceFile {
    /// 校验并打开本地文件：合法 UTF-8 路径在同一份 mmap 上单趟完成严格校验与稀疏索引，
    /// 其余编码/非法/二进制/编码不匹配回退既有逻辑，字段与旧 validate + open 逐项一致。
    pub fn open_validated(
        path: &Path,
        source_path: &Path,
        compressed: bool,
        requested_encoding: Option<&str>,
        generation: u64,
        progress: Option<&dyn Fn(u32)>,
        cancel: Option<&dyn Fn() -> bool>,
    ) -> Result<ValidatedSource, CoreError> {
        let resolved = std::fs::canonicalize(path)?;
        let canonical_requested = text_validation::normalize_requested_encoding(requested_encoding)
            .map_err(validation_error_to_core)?;
        let file = File::open(&resolved)?;
        let metadata = file.metadata()?;
        let size = metadata.len();
        let mmap = if size > 0 {
            Some(unsafe { MmapOptions::new().map(&file)? })
        } else {
            None
        };
        let data: &[u8] = mmap.as_ref().map(|m| &m[..]).unwrap_or(&[]);

        let quick = match progress {
            Some(callback) => {
                let quick_progress =
                    |pct: u32| callback((pct.min(100) as u64 * 85 / 100) as u32);
                text_validation::inspect_mapped_quick_for_open(
                    data,
                    &metadata,
                    &resolved,
                    canonical_requested,
                    cancel,
                    Some(&quick_progress),
                )
            }
            None => text_validation::inspect_mapped_quick_for_open(
                data,
                &metadata,
                &resolved,
                canonical_requested,
                cancel,
                None,
            ),
        }
        .map_err(validation_error_to_core)?;
        let (inspection, index) = quick;

        if inspection.status == "valid" {
            if let Some(callback) = progress {
                callback(85);
            }
            if let Some(index) = index {
                let sp = encoding::spec(&inspection.encoding);
                let content_fingerprint = content_fingerprint(data);
                let source = Self {
                    path: path.to_path_buf(),
                    source_path: source_path.to_path_buf(),
                    compressed,
                    size,
                    encoding: inspection.encoding.clone(),
                    encoding_label: sp.label.to_string(),
                    encoding_source: inspection
                        .encoding_source
                        .clone()
                        .unwrap_or_else(|| "user".to_string()),
                    backing: match mmap {
                        Some(m) => Backing::Mmap(Arc::new(m)),
                        None => Backing::Empty,
                    },
                    index,
                    generation,
                    content_fingerprint,
                    latest_timestamp: OnceLock::new(),
                    cutoff_bytes: None,
                };
                return Ok(ValidatedSource { inspection, source });
            }
            let mut source = Self::open(
                path,
                source_path,
                compressed,
                Some(inspection.encoding.as_str()),
                generation,
            )?;
            if let Some(encoding_source) = inspection.encoding_source.as_deref() {
                source.encoding_source = encoding_source.to_string();
            }
            return Ok(ValidatedSource { inspection, source });
        }

        let full = match progress {
            Some(callback) => {
                let full_progress =
                    |pct: u32| callback(85 + (pct.min(100) as u64 * 10 / 100) as u32);
                text_validation::inspect_full_for_open(
                    path,
                    requested_encoding,
                    cancel,
                    Some(&full_progress),
                )
            }
            None => text_validation::inspect_full_for_open(
                path,
                requested_encoding,
                cancel,
                None,
            ),
        }
        .map_err(validation_error_to_core)?;
        if let Some(callback) = progress {
            callback(95);
        }
        if full.status != "valid" {
            return Err(CoreError::InvalidLog(Box::new(full)));
        }
        let mut source = Self::open(
            path,
            source_path,
            compressed,
            Some(full.encoding.as_str()),
            generation,
        )?;
        if let Some(encoding_source) = full.encoding_source.as_deref() {
            source.encoding_source = encoding_source.to_string();
        }
        Ok(ValidatedSource {
            inspection: full,
            source,
        })
    }

    /// 从任意字节源构造不可变源版本；空文件/读取边界得到一致的空目录语义。
    pub fn from_provider(
        provider: &dyn SourceProvider,
        requested_encoding: Option<&str>,
        generation: u64,
    ) -> Result<Self, CoreError> {
        Self::from_memory(provider.name(), provider.bytes()?, requested_encoding, generation)
    }

    pub fn open(
        path: &Path,
        source_path: &Path,
        compressed: bool,
        requested_encoding: Option<&str>,
        generation: u64,
    ) -> Result<Self, CoreError> {
        let file = File::open(path)?;
        let size = file.metadata()?.len();
        let mmap = if size > 0 {
            Some(unsafe { MmapOptions::new().map(&file)? })
        } else {
            None
        };
        let data: &[u8] = mmap.as_ref().map(|m| &m[..]).unwrap_or(&[]);
        let sample_len = (size as usize).min(65536);
        let detection = encoding::resolve_encoding(requested_encoding, &data[..sample_len])
            .map_err(CoreError::InvalidEncoding)?;
        let sp: EncodingSpec = encoding::spec(&detection.encoding);
        let index = LineIndex::build(data, &detection.encoding);
        let content_fingerprint = content_fingerprint(data);
        Ok(Self {
            path: path.to_path_buf(),
            source_path: source_path.to_path_buf(),
            compressed,
            size,
            encoding: detection.encoding,
            encoding_label: sp.label.to_string(),
            encoding_source: detection.source,
            backing: match mmap {
                Some(m) => Backing::Mmap(Arc::new(m)),
                None => Backing::Empty,
            },
            index,
            generation,
            content_fingerprint,
            latest_timestamp: OnceLock::new(),
            cutoff_bytes: None,
        })
    }

    /// 用内存字节构建源版本（核心测试与未来非文件源复用同一索引/查询语义）。
    pub fn from_memory(
        name: &str,
        bytes: Vec<u8>,
        requested_encoding: Option<&str>,
        generation: u64,
    ) -> Result<Self, CoreError> {
        let sample_len = bytes.len().min(65536);
        let detection = encoding::resolve_encoding(requested_encoding, &bytes[..sample_len])
            .map_err(CoreError::InvalidEncoding)?;
        let sp = encoding::spec(&detection.encoding);
        let index = LineIndex::build(&bytes, &detection.encoding);
        let size = bytes.len() as u64;
        let path = PathBuf::from(name);
        let content_fingerprint = content_fingerprint(&bytes);
        let backing = if bytes.is_empty() {
            Backing::Empty
        } else {
            Backing::Memory(Arc::new(bytes))
        };
        Ok(Self {
            path: path.clone(),
            source_path: path,
            compressed: false,
            size,
            encoding: detection.encoding,
            encoding_label: sp.label.to_string(),
            encoding_source: detection.source,
            backing,
            index,
            generation,
            content_fingerprint,
            latest_timestamp: OnceLock::new(),
            cutoff_bytes: None,
        })
    }

    /// 创建绑定到截止字节的不可变视图：后续追加/截断不影响该视图内容。
    pub fn cutoff_view(&self, cutoff_bytes: u64, generation: u64) -> Self {
        let effective = cutoff_bytes.min(self.size) as usize;
        let prefix = &self.data()[..effective];
        let index = LineIndex::build(prefix, &self.encoding);
        let sp = encoding::spec(&self.encoding);
        let content_fingerprint = content_fingerprint(prefix);
        let backing = match &self.backing {
            Backing::Mmap(mmap) => Backing::Mmap(mmap.clone()),
            Backing::Memory(bytes) => Backing::Memory(bytes.clone()),
            Backing::Empty => Backing::Empty,
        };
        Self {
            path: self.path.clone(),
            source_path: self.source_path.clone(),
            compressed: self.compressed,
            size: effective as u64,
            encoding: self.encoding.clone(),
            encoding_label: sp.label.to_string(),
            encoding_source: self.encoding_source.clone(),
            backing,
            index,
            generation,
            content_fingerprint,
            latest_timestamp: OnceLock::new(),
            cutoff_bytes: Some(effective as u64),
        }
    }

    pub fn data(&self) -> &[u8] {
        let max = self.size as usize;
        match &self.backing {
            Backing::Mmap(m) => &m[..max.min(m.len())],
            Backing::Memory(bytes) => &bytes[..max.min(bytes.len())],
            Backing::Empty => &[],
        }
    }

    /// 打开时记录的内容采样指纹；用于导出等操作校验磁盘视图仍与当前快照一致。
    pub fn content_fingerprint(&self) -> &str {
        &self.content_fingerprint
    }

    /// 当前源前 `prefix_len` 字节的内容指纹是否与期望记录一致（与增量追加共用前缀防线）。
    pub fn prefix_matches_fingerprint(&self, prefix_len: u64, expected: &str) -> bool {
        match usize::try_from(prefix_len) {
            Ok(len) => content_prefix_matches(self.data(), len, expected),
            Err(_) => false,
        }
    }

    pub fn line_count(&self) -> u64 {
        self.index.line_count
    }

    pub fn sample(&self) -> &[u8] {
        let limit = (self.size as usize).min(65536);
        &self.data()[..limit]
    }

    /// 全文件最大可解析时间戳（auto 格式）；结果按源版本缓存，增量追加只扫描后缀行延续。
    pub fn latest_timestamp(&self) -> Option<chrono::NaiveDateTime> {
        *self.latest_timestamp.get_or_init(|| {
            #[cfg(test)]
            latest_scan_probe::record_init(self.data().as_ptr() as usize);
            self.scan_latest_timestamp_from(0)
        })
    }

    /// 扫描 `[from_line, line_count)` 的并行块级最大 auto 时间戳（块内按逻辑行号跳过前缀行）。
    fn scan_latest_timestamp_from(&self, from_line: u64) -> Option<chrono::NaiveDateTime> {
        #[cfg(test)]
        {
            let (result, counter) =
                self.scan_latest_timestamp_from_impl::<TestLatestScanCounter>(from_line);
            latest_scan_probe::record_scan(
                self.data().as_ptr() as usize,
                from_line,
                counter.total(),
            );
            result
        }
        #[cfg(not(test))]
        {
            self.scan_latest_timestamp_from_impl::<NoLatestScanCounter>(from_line)
                .0
        }
    }

    fn scan_latest_timestamp_from_impl<C: LatestScanCounter>(
        &self,
        from_line: u64,
    ) -> (Option<chrono::NaiveDateTime>, C) {
        let ranges = self.chunk_ranges_from(from_line);
        if ranges.is_empty() {
            return (None, C::default());
        }
        let line_break = self.index.line_break;
        let scan_range = |range: &ChunkRange<'_>| -> (Option<chrono::NaiveDateTime>, C) {
            let mut latest: Option<chrono::NaiveDateTime> = None;
            let mut counter = C::default();
            for (idx, bytes) in SourceFile::chunk_iter(range.bytes, range.line_start, line_break) {
                if idx < from_line {
                    continue;
                }
                counter.add(1);
                let text = self.decode_cow(bytes);
                if let Some(ts) = crate::time_index::parse_time_for_filter(&text, "auto") {
                    if latest.map(|value| ts > value).unwrap_or(true) {
                        latest = Some(ts);
                    }
                }
            }
            (latest, counter)
        };
        if ranges.len() == 1 {
            return scan_range(&ranges[0]);
        }
        crate::parallel::install(|| {
            use rayon::prelude::*;
            ranges
                .par_iter()
                .map(|range| scan_range(range))
                .reduce(|| (None, C::default()), merge_latest_scan::<C>)
        })
    }

    pub fn reindex_with_encoding(&mut self, requested: Option<&str>) -> Result<(), CoreError> {
        let detection = encoding::resolve_encoding(requested, self.sample())
            .map_err(CoreError::InvalidEncoding)?;
        let sp = encoding::spec(&detection.encoding);
        self.index = LineIndex::build(self.data(), &detection.encoding);
        self.encoding = detection.encoding;
        self.encoding_label = sp.label.to_string();
        self.encoding_source = detection.source;
        self.latest_timestamp = OnceLock::new();
        Ok(())
    }

    pub fn raw_lines(&self) -> RawLineIter<'_> {
        RawLineIter::from_start(&self.index, self.data())
    }

    pub fn raw_line(&self, line: u64) -> Option<&[u8]> {
        self.index.line_slice(self.data(), line)
    }

    pub fn line_byte_range(&self, line: u64) -> Option<(u64, u64)> {
        self.index.line_byte_range(self.data(), line)
    }

    pub fn line_of_byte_offset(&self, offset: u64) -> Option<u64> {
        self.index.line_of_offset(self.data(), offset.min(self.size) as usize)
    }

    /// 物理行内容字节（去掉 CRLF 切分后残留的行尾 CR，与显示/导出/搜索共享同一语义）。
    pub fn line_content_bytes<'a>(&self, bytes: &'a [u8]) -> &'a [u8] {
        encoding::trim_line_cr(bytes, &self.encoding)
    }

    /// 解码物理行内容（不包含行尾 CR）。
    pub fn decode_line(&self, bytes: &[u8]) -> String {
        encoding::decode_bytes(self.line_content_bytes(bytes), &self.encoding)
    }

    /// 零拷贝解码物理行内容（不包含行尾 CR）。
    pub fn decode_cow<'a>(&self, bytes: &'a [u8]) -> std::borrow::Cow<'a, str> {
        encoding::decode_cow(self.line_content_bytes(bytes), &self.encoding)
    }

    /// 按检查点切分独立的行块（每块包含首行号与字节范围），供并行扫描。
    pub fn chunks(&self) -> Vec<(u64, &[u8])> {
        let data = self.data();
        if self.index.checkpoints.is_empty() || self.index.line_count == 0 {
            return Vec::new();
        }
        let mut out = Vec::with_capacity(self.index.checkpoints.len());
        for (i, cp) in self.index.checkpoints.iter().enumerate() {
            let start = cp.offset as usize;
            let end = self
                .index
                .checkpoints
                .get(i + 1)
                .map(|next| next.offset as usize)
                .unwrap_or(data.len());
            if start < end {
                out.push((cp.line, &data[start..end]));
            }
        }
        out
    }

    /// 切分与 [from_line, line_count) 相交的块，带块行范围，供增量/范围扫描。
    pub fn chunk_ranges_from(&self, from_line: u64) -> Vec<ChunkRange<'_>> {
        let data = self.data();
        let total = self.index.line_count;
        if self.index.checkpoints.is_empty() || total == 0 || from_line >= total {
            return Vec::new();
        }
        let mut out = Vec::new();
        for (i, cp) in self.index.checkpoints.iter().enumerate() {
            let line_end = self
                .index
                .checkpoints
                .get(i + 1)
                .map(|next| next.line)
                .unwrap_or(total)
                .min(total);
            if line_end <= from_line || cp.line >= total {
                continue;
            }
            let start = cp.offset as usize;
            let end = self
                .index
                .checkpoints
                .get(i + 1)
                .map(|next| next.offset as usize)
                .unwrap_or(data.len());
            if start < end {
                out.push(ChunkRange {
                    line_start: cp.line,
                    line_end,
                    bytes: &data[start..end],
                });
            }
        }
        out
    }

    /// 基于旧版本目录只扫描新追加字节，返回新源与是否改写了旧最后一行。
    /// 前置条件：文件在同一 inode 上追加，编码/换行模式与旧版本一致（保留旧编码元数据）。
    pub fn open_incremental(
        old: &SourceFile,
        _requested_encoding: Option<&str>,
        generation: u64,
    ) -> Result<(Self, bool), CoreError> {
        let file = File::open(&old.path)?;
        let size = file.metadata()?.len();
        if size <= old.size {
            return Err(CoreError::InvalidData("file not appended".into()));
        }
        let mmap = unsafe { MmapOptions::new().map(&file)? };
        let data: &[u8] = &mmap[..];
        // 仅当旧前缀内容未改写（采样指纹一致）时才允许增量扩展；同 inode 的 copytruncate/原地重写（即使更大）必须重建。
        let old_len = usize::try_from(old.size).unwrap_or(usize::MAX);
        if old_len > data.len()
            || !content_prefix_matches(data, old_len, &old.content_fingerprint)
        {
            return Err(CoreError::AppendConflict(
                "file prefix changed since previous version".into(),
            ));
        }
        let sp = encoding::spec(&old.encoding);
        let index = LineIndex::extend(&old.index, old.data(), data, &old.encoding);
        let touched_last_line =
            old.line_count() > 0 && !old.data().ends_with(old.index.line_break);
        let content_fingerprint = content_fingerprint(data);
        let source = Self {
            path: old.path.clone(),
            source_path: old.source_path.clone(),
            compressed: old.compressed,
            size,
            encoding: old.encoding.clone(),
            encoding_label: sp.label.to_string(),
            encoding_source: old.encoding_source.clone(),
            backing: Backing::Mmap(Arc::new(mmap)),
            index,
            generation,
            content_fingerprint,
            latest_timestamp: OnceLock::new(),
            cutoff_bytes: None,
        };
        // 旧版本已缓存最大时间戳时，只扫描新增/被补全的后缀行增量延续缓存。
        if let Some(old_latest) = old.latest_timestamp.get() {
            let mut latest = *old_latest;
            let start_line = if touched_last_line {
                old.line_count().saturating_sub(1)
            } else {
                old.line_count()
            };
            if let Some(suffix) = source.scan_latest_timestamp_from(start_line) {
                if latest.map(|value| suffix > value).unwrap_or(true) {
                    latest = Some(suffix);
                }
            }
            let _ = source.latest_timestamp.set(latest);
        }
        Ok((source, touched_last_line))
    }

    pub fn chunk_iter<'a>(chunk: &'a [u8], line_start: u64, line_break: &'static [u8]) -> RawLineIter<'a> {
        RawLineIter::from_chunk(chunk, line_start, line_break)
    }

    pub fn decode_trimmed(&self, bytes: &[u8]) -> String {
        self.decode_line(bytes)
            .trim_end_matches(['\r', '\n'])
            .to_string()
    }

    pub fn read_physical(&self, line: u64) -> Option<String> {
        let bytes = self.raw_line(line)?;
        Some(self.decode_line(bytes))
    }

    pub fn read_physical_trimmed(&self, line: u64) -> Option<String> {
        let bytes = self.raw_line(line)?;
        Some(self.decode_trimmed(bytes))
    }

    /// 按输入顺序批量读取物理行内容；每项与逐行 `read_physical(lines[i])` 逐字节一致。
    ///
    /// 保留输入顺序、重复项返回相同内容、越界位置返回 None、空列表直接返回空；
    /// 内部按行号排序去重后以检查点感知游标读取（同块顺序推进、跨块跳转），只解码目标行。
    pub fn read_physical_lines(&self, lines: &[u64]) -> Vec<Option<String>> {
        let n = lines.len();
        if n == 0 {
            return Vec::new();
        }
        let mut out = vec![None; n];
        if self.line_count() == 0 {
            return out;
        }
        let line_count = self.line_count();
        let mut order: Vec<usize> = Vec::with_capacity(n);
        order.extend((0..n).filter(|&i| lines[i] < line_count));
        if order.is_empty() {
            return out;
        }
        if !order
            .windows(2)
            .all(|window| lines[window[0]] < lines[window[1]])
        {
            order.sort_by_key(|&i| (lines[i], i));
        }
        let mut cursor = SortedLineCursor::new(self);
        let mut pos = 0;
        while pos < order.len() {
            let line = lines[order[pos]];
            let first = pos;
            pos += 1;
            while pos < order.len() && lines[order[pos]] == line {
                pos += 1;
            }
            let text = cursor.read_line(line);
            let group = &order[first..pos];
            if let Some((last, rest)) = group.split_last() {
                for &i in rest {
                    out[i] = text.clone();
                }
                out[*last] = text;
            }
        }
        out
    }

    /// 顺序读取连续物理行窗口；返回长度固定为 count，越界位置为 None。
    pub fn read_physical_window(&self, start: u64, count: usize) -> Vec<Option<String>> {
        let mut out = Vec::with_capacity(count);
        if count == 0 {
            return out;
        }
        let mut iter_opt = RawLineIter::from_line(&self.index, self.data(), start);
        for offset in 0..count {
            let line = start + offset as u64;
            if line >= self.line_count() {
                out.push(None);
                continue;
            }
            match iter_opt.as_mut().and_then(|it| it.next()) {
                Some((_, bytes)) => out.push(Some(self.decode_line(bytes))),
                None => out.push(None),
            }
        }
        out
    }

    pub fn json_sample_lines(&self, max_lines: usize) -> Vec<String> {
        let mut out = Vec::new();
        for (_, bytes) in self.raw_lines() {
            let text = self.decode_line(bytes);
            let trimmed = text.trim_end_matches(['\r', '\n']);
            if !trimmed.trim().is_empty() {
                out.push(trimmed.to_string());
                if out.len() >= max_lines {
                    break;
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Seek, Write};

    fn temp_file(bytes: &[u8]) -> tempfile::NamedTempFile {
        let mut f = tempfile::NamedTempFile::new().unwrap();
        f.write_all(bytes).unwrap();
        f.flush().unwrap();
        f
    }

    #[test]
    fn index_semantics_match_line_count_cases() {
        for (content, expect) in [
            ("", 0usize),
            ("a", 1),
            ("a\n", 1),
            ("\n", 1),
            ("a\nb", 2),
            ("a\nb\n", 2),
            ("a\r\nb\r\n", 2),
        ] {
            let idx = LineIndex::build(content.as_bytes(), "utf-8");
            assert_eq!(idx.line_count, expect as u64, "content={content:?}");
        }
    }

    #[test]
    fn random_line_lookup_and_bounds() {
        let mut content = String::new();
        for i in 0..5000 {
            content.push_str(&format!("line-{i:05} payload\n"));
        }
        let data = content.as_bytes();
        let idx = LineIndex::build(data, "utf-8");
        assert_eq!(idx.line_count, 5000);
        for target in [0u64, 1, 999, 2048, 4999] {
            let slice = idx.line_slice(data, target).unwrap();
            assert_eq!(std::str::from_utf8(slice).unwrap(), format!("line-{target:05} payload"));
        }
        assert!(idx.line_slice(data, 5000).is_none());
    }

    #[test]
    fn bom_is_skipped() {
        let f = temp_file(b"\xef\xbb\xbfhello\nworld\n");
        let src = SourceFile::open(f.path(), f.path(), false, None, 1).unwrap();
        assert_eq!(src.encoding, "utf-8");
        assert_eq!(src.line_count(), 2);
        assert_eq!(src.read_physical(0).unwrap(), "hello");
        assert_eq!(src.read_physical(1).unwrap(), "world");
    }

    #[test]
    fn file_bom_is_skipped_only_at_file_start_and_line_bom_is_content() {
        let src = SourceFile::from_memory(
            "bom.log",
            b"\xef\xbb\xbfalpha\n\xef\xbb\xbfERROR beta\n\xef\xbb\xbf\xef\xbb\xbfdouble\n"
                .to_vec(),
            Some("utf-8"),
            1,
        )
        .unwrap();
        assert_eq!(src.line_count(), 3);
        assert_eq!(src.read_physical(0).as_deref(), Some("alpha"));
        assert_eq!(
            src.read_physical(1).as_deref(),
            Some("\u{feff}ERROR beta"),
            "中间行行首 U+FEFF 是内容，不得按文件级 BOM 剥离"
        );
        assert_eq!(
            src.read_physical(2).as_deref(),
            Some("\u{feff}\u{feff}double")
        );
        assert_eq!(
            src.decode_line(b"\xef\xbb\xbfERROR"),
            "\u{feff}ERROR",
            "按行解码契约与 read_physical 一致"
        );

        let mut le = b"\xff\xfe".to_vec();
        for unit in "ok\n\u{feff}ERROR\r\n".encode_utf16() {
            le.extend_from_slice(&unit.to_le_bytes());
        }
        let le_src =
            SourceFile::from_memory("bom16le.log", le, Some("utf-16-le"), 2).unwrap();
        assert_eq!(le_src.line_count(), 2);
        assert_eq!(le_src.read_physical(0).as_deref(), Some("ok"));
        assert_eq!(le_src.read_physical(1).as_deref(), Some("\u{feff}ERROR"));

        let mut be = b"\xfe\xff".to_vec();
        for unit in "ok\n\u{feff}ERROR\r\n".encode_utf16() {
            be.extend_from_slice(&unit.to_be_bytes());
        }
        let be_src =
            SourceFile::from_memory("bom16be.log", be, Some("utf-16-be"), 3).unwrap();
        assert_eq!(be_src.read_physical(1).as_deref(), Some("\u{feff}ERROR"));
    }

    #[test]
    fn crlf_line_content_contract_applies_to_decode_and_physical_reads() {
        let f = temp_file(b"alpha\r\nbeta\r\n\r\n");
        let src = SourceFile::open(f.path(), f.path(), false, None, 1).unwrap();
        assert_eq!(src.line_count(), 3);
        assert_eq!(src.read_physical(0).as_deref(), Some("alpha"));
        assert_eq!(src.read_physical(1).as_deref(), Some("beta"));
        assert_eq!(src.read_physical(2).as_deref(), Some(""));
        assert_eq!(src.read_physical_trimmed(1).as_deref(), Some("beta"));
        assert_eq!(
            src.read_physical_window(0, 3),
            vec![
                Some("alpha".to_string()),
                Some("beta".to_string()),
                Some(String::new())
            ]
        );
        // raw lines 仍保留原始字节，但内容解码与匹配字节契约去除 CRLF 的行尾 CR
        assert_eq!(src.raw_line(0), Some(&b"alpha\r"[..]));
        assert_eq!(src.line_content_bytes(&b"alpha\r"[..]), b"alpha");
        assert_eq!(src.decode_line(&b"alpha\r"[..]), "alpha");
        assert_eq!(src.decode_cow(&b"alpha\r"[..]), "alpha");

        let utf16: Vec<u8> = "alpha\r\nbeta\r\n"
            .encode_utf16()
            .flat_map(|u| u.to_be_bytes())
            .collect();
        let uf = temp_file(&utf16);
        let usrc =
            SourceFile::open(uf.path(), uf.path(), false, Some("utf-16-be"), 2).unwrap();
        assert_eq!(usrc.line_count(), 2);
        assert_eq!(usrc.read_physical(0).as_deref(), Some("alpha"));
        assert_eq!(usrc.read_physical(1).as_deref(), Some("beta"));
    }

    #[test]
    fn extend_matches_full_rebuild_across_appends() {
        let cases: &[(&[u8], &[u8], &str)] = &[
            (b"", b"a", "utf-8"),
            (b"a", b"b", "utf-8"),
            (b"a", b"\nb", "utf-8"),
            (b"a", b"\n", "utf-8"),
            (b"a\n", b"b", "utf-8"),
            (b"a\n", b"b\n", "utf-8"),
            (b"a\n", b"\n", "utf-8"),
            (b"a\r\n", b"b\r\nc", "utf-8"),
            (b"\n", b"\n\n", "utf-8"),
            (b"\xef\xbb\xbf", b"hello\nworld", "utf-8"),
            (b"\xef\xbb\xbf", b"\n\n", "utf-8"),
        ];
        for (old_bytes, suffix, encoding) in cases {
            let old_idx = LineIndex::build(old_bytes, encoding);
            let mut combined = old_bytes.to_vec();
            combined.extend_from_slice(suffix);
            let extended = LineIndex::extend(&old_idx, old_bytes, &combined, encoding);
            let full = LineIndex::build(&combined, encoding);
            assert_eq!(extended.line_count, full.line_count, "old={old_bytes:?} suffix={suffix:?}");
            assert_eq!(extended.checkpoints, full.checkpoints, "old={old_bytes:?} suffix={suffix:?}");
            assert_eq!(extended.next_checkpoint, full.next_checkpoint);
        }

        // UTF-16 LE 追加
        let encode = |s: &str| -> Vec<u8> {
            let mut out = Vec::new();
            for ch in s.encode_utf16() {
                out.extend_from_slice(&ch.to_le_bytes());
            }
            out
        };
        let old_bytes = encode("a\nb");
        let suffix = encode("\nc\n");
        let mut combined = old_bytes.clone();
        combined.extend_from_slice(&suffix);
        let old_idx = LineIndex::build(&old_bytes, "utf-16-le");
        let extended = LineIndex::extend(&old_idx, &old_bytes, &combined, "utf-16-le");
        let full = LineIndex::build(&combined, "utf-16-le");
        assert_eq!(extended.line_count, full.line_count);
        assert_eq!(extended.checkpoints, full.checkpoints);

        // 跨越多个 1MiB 检查点阈值，连续多轮追加
        let mut base = String::new();
        let mut i = 0;
        while base.len() < (BLOCK_BYTES as usize) + 5000 {
            base.push_str(&format!("line {i:06} payload\n"));
            i += 1;
        }
        let mut old_bytes = base.into_bytes();
        let mut old_idx = LineIndex::build(&old_bytes, "utf-8");
        assert!(old_idx.checkpoints.len() >= 2);
        for step in 0..3 {
            let mut new_bytes = old_bytes.clone();
            for j in 0..7000 {
                new_bytes.extend_from_slice(format!("append {step}-{j:05} data\n").as_bytes());
            }
            let extended =
                LineIndex::extend(&old_idx, &old_bytes, &new_bytes, "utf-8");
            let full = LineIndex::build(&new_bytes, "utf-8");
            assert_eq!(extended.line_count, full.line_count);
            assert_eq!(extended.checkpoints, full.checkpoints);
            assert_eq!(extended.next_checkpoint, full.next_checkpoint);
            old_bytes = new_bytes;
            old_idx = extended;
        }
        // 无尾部换行的旧前缀被追加补完
        let mut new_bytes = old_bytes.clone();
        new_bytes.extend_from_slice(b"tail without newline");
        let extended = LineIndex::extend(&old_idx, &old_bytes, &new_bytes, "utf-8");
        let full = LineIndex::build(&new_bytes, "utf-8");
        assert_eq!(extended.line_count, full.line_count);
        assert_eq!(extended.checkpoints, full.checkpoints);
    }

    #[test]
    fn open_incremental_reads_appended_lines() {
        let mut f = tempfile::NamedTempFile::new().unwrap();
        f.write_all(b"one\ntwo").unwrap();
        f.flush().unwrap();
        let old = SourceFile::open(f.path(), f.path(), false, None, 1).unwrap();
        assert_eq!(old.line_count(), 2);
        use std::fs::OpenOptions;
        let mut handle = OpenOptions::new().append(true).open(f.path()).unwrap();
        handle.write_all(b"\nthree\nfour").unwrap();
        handle.flush().unwrap();
        let (extended, touched) = SourceFile::open_incremental(&old, None, 2).unwrap();
        assert!(touched);
        assert_eq!(extended.line_count(), 4);
        assert_eq!(extended.read_physical(0).unwrap(), "one");
        assert_eq!(extended.read_physical(1).unwrap(), "two");
        assert_eq!(extended.read_physical(2).unwrap(), "three");
        assert_eq!(extended.read_physical(3).unwrap(), "four");
    }

    #[test]
    fn utf16_line_breaks_must_be_code_unit_aligned() {
        // U+4E00 一 + U+0A10 古木基文：UTF-16BE 字节为 4E 00 0A 10，
        // 奇数偏移处出现 00 0A 伪换行序列，不得把合法 UTF-16 行切断。
        let be_units: [u16; 6] = [0x4E00, 0x0A10, 0x000A, 0x006F, 0x006B, 0x000A];
        let mut be = Vec::new();
        for unit in be_units {
            be.extend_from_slice(&unit.to_be_bytes());
        }
        let be_source =
            SourceFile::from_memory("be.log", be, Some("utf-16-be"), 1).unwrap();
        assert_eq!(be_source.line_count(), 2, "UTF-16BE 不应在奇数偏移伪换行处切行");
        assert_eq!(be_source.read_physical(0).as_deref(), Some("一\u{0A10}"));
        assert_eq!(be_source.read_physical(1).as_deref(), Some("ok"));

        // U+0A10 + U+4E00 的 UTF-16LE 字节 10 0A 00 4E 在奇数偏移出现 0A 00 伪换行。
        let le_units: [u16; 6] = [0x0A10, 0x4E00, 0x000A, 0x006F, 0x006B, 0x000A];
        let mut le = Vec::new();
        for unit in le_units {
            le.extend_from_slice(&unit.to_le_bytes());
        }
        let le_source =
            SourceFile::from_memory("le.log", le, Some("utf-16-le"), 2).unwrap();
        assert_eq!(le_source.line_count(), 2, "UTF-16LE 不应在奇数偏移伪换行处切行");
        assert_eq!(le_source.read_physical(0).as_deref(), Some("\u{0A10}一"));
        assert_eq!(le_source.read_physical(1).as_deref(), Some("ok"));
        assert_eq!(
            le_source.raw_lines().map(|(_, bytes)| bytes.len()).collect::<Vec<_>>(),
            vec![4, 4]
        );
    }

    #[test]
    fn utf16_and_gbk_line_indexing() {
        let mut bytes = Vec::new();
        for ch in "a\nb\n".encode_utf16() {
            bytes.extend_from_slice(&ch.to_le_bytes());
        }
        let f = temp_file(&bytes);
        let src = SourceFile::open(f.path(), f.path(), false, None, 1).unwrap();
        assert_eq!(src.encoding, "utf-16-le");
        assert_eq!(src.line_count(), 2);
        assert_eq!(src.read_physical(0).unwrap(), "a");
        assert_eq!(src.read_physical(1).unwrap(), "b");

        let (gbk, _, _) = encoding_rs::GBK.encode("中文\n日志\n");
        let f2 = temp_file(&gbk);
        let src2 = SourceFile::open(f2.path(), f2.path(), false, Some("gbk"), 1).unwrap();
        assert_eq!(src2.line_count(), 2);
        assert_eq!(src2.read_physical(0).unwrap(), "中文");
    }

    #[test]
    fn scan_source_matches_source_file_across_encodings_and_bom_boundaries() {
        use crate::search::LineMatcher;
        let matcher = LineMatcher::compile("ERROR", false, false, false, false).unwrap();
        let mut utf16_le = b"\xff\xfe".to_vec();
        for unit in "ok\n\u{feff}ERROR\r\nlast".encode_utf16() {
            utf16_le.extend_from_slice(&unit.to_le_bytes());
        }
        let mut utf16_be = b"\xfe\xff".to_vec();
        for unit in "ok\nERROR\r\nlast\n".encode_utf16() {
            utf16_be.extend_from_slice(&unit.to_be_bytes());
        }
        let (gbk, _, _) = encoding_rs::GBK.encode("中文日志\r\nERROR 行\n错误\n");
        let cases: Vec<Vec<u8>> = vec![
            Vec::new(),
            b"\xef\xbb\xbf".to_vec(),
            b"\xef\xbb".to_vec(),
            b"\xef".to_vec(),
            b"\xff\xfe".to_vec(),
            b"\xfe\xff".to_vec(),
            b"\xef\xbb\xbfalpha\r\n\xef\xbb\xbfERROR beta\r\nlong ".to_vec(),
            b"alpha\r\nERROR tail".to_vec(),
            b"a\nb\n".to_vec(),
            b"single line no newline".to_vec(),
            utf16_le,
            utf16_be,
            gbk.into_owned(),
            b"caf\xe9 ERROR\r\nline2".to_vec(),
        ];
        for (index, bytes) in cases.iter().enumerate() {
            let file = temp_file(bytes);
            let full = SourceFile::open(file.path(), file.path(), false, None, 1);
            let scan = ScanSource::open(file.path());
            match (full, scan) {
                (Ok(src), Ok(scan)) => {
                    assert_eq!(
                        src.encoding,
                        scan.encoding(),
                        "case {index}: 编码检测必须与 SourceFile 一致"
                    );
                    assert_eq!(
                        src.index.line_break.len() == 1,
                        scan.is_single_byte_line_break(),
                        "case {index}: 换行模式必须一致"
                    );
                    let expected: Vec<(u64, Vec<u8>, String, bool)> = src
                        .raw_lines()
                        .map(|(idx, bytes)| {
                            let matched = if src.index.line_break.len() == 1 {
                                matcher.matches_bytes_with_encoding(bytes, true, &src.encoding)
                            } else {
                                matcher.matches_text(&src.decode_line(bytes))
                            };
                            (idx, bytes.to_vec(), src.decode_line(bytes), matched)
                        })
                        .collect();
                    let actual: Vec<(u64, Vec<u8>, String, bool)> = scan
                        .raw_lines()
                        .map(|(idx, bytes)| {
                            let matched = if scan.is_single_byte_line_break() {
                                matcher.matches_bytes_with_encoding(bytes, true, scan.encoding())
                            } else {
                                matcher.matches_text(&scan.decode_line(bytes))
                            };
                            (idx, bytes.to_vec(), scan.decode_line(bytes), matched)
                        })
                        .collect();
                    assert_eq!(expected, actual, "case {index}: bytes={bytes:?}");
                    assert_eq!(
                        src.index.bom_len, scan.bom_len,
                        "case {index}: BOM 偏移必须与 LineIndex 一致"
                    );
                }
                (Err(_), Err(_)) => {}
                (full, scan) => panic!(
                    "case {index}: SourceFile/ScanSource 打开结果不一致: full_ok={} scan_ok={}",
                    full.is_ok(),
                    scan.is_ok()
                ),
            }
        }
    }

    fn map_test_validation_error(error: crate::text_validation::ValidationError) -> CoreError {
        match error {
            crate::text_validation::ValidationError::Io(err) => CoreError::Io(err),
            crate::text_validation::ValidationError::Cancelled => CoreError::Cancelled,
            crate::text_validation::ValidationError::UnsupportedEncoding(message) => {
                CoreError::InvalidEncoding(message)
            }
        }
    }

    fn legacy_open_for_compare(
        path: &Path,
        source_path: &Path,
        compressed: bool,
        requested: Option<&str>,
        generation: u64,
    ) -> Result<(crate::text_validation::TextInspection, SourceFile), CoreError> {
        let inspection = crate::text_validation::validate_log_file(path, requested)
            .map_err(map_test_validation_error)?;
        if inspection.status != "valid" {
            return Err(CoreError::InvalidLog(Box::new(inspection)));
        }
        let mut source = SourceFile::open(
            path,
            source_path,
            compressed,
            Some(inspection.encoding.as_str()),
            generation,
        )?;
        if let Some(encoding_source) = inspection.encoding_source.as_deref() {
            source.encoding_source = encoding_source.to_string();
        }
        Ok((inspection, source))
    }

    fn assert_line_index_eq(left: &LineIndex, right: &LineIndex) {
        assert_eq!(left.checkpoints, right.checkpoints);
        assert_eq!(left.line_count, right.line_count);
        assert_eq!(left.bom_len, right.bom_len);
        assert_eq!(left.line_break, right.line_break);
        assert_eq!(left.size, right.size);
        assert_eq!(left.next_checkpoint, right.next_checkpoint);
    }

    fn assert_source_eq(left: &SourceFile, right: &SourceFile) {
        assert_eq!(left.path, right.path);
        assert_eq!(left.source_path, right.source_path);
        assert_eq!(left.compressed, right.compressed);
        assert_eq!(left.size, right.size);
        assert_eq!(left.encoding, right.encoding);
        assert_eq!(left.encoding_label, right.encoding_label);
        assert_eq!(left.encoding_source, right.encoding_source);
        assert_line_index_eq(&left.index, &right.index);
        assert_eq!(left.generation, right.generation);
        assert_eq!(left.content_fingerprint(), right.content_fingerprint());
        assert_eq!(left.latest_timestamp.get(), right.latest_timestamp.get());
        assert_eq!(left.cutoff_bytes, right.cutoff_bytes);
        assert_eq!(left.data(), right.data());
        assert_eq!(left.sample(), right.sample());
    }

    fn assert_core_error_eq(actual: &CoreError, expected: &CoreError) {
        match (actual, expected) {
            (CoreError::Io(a), CoreError::Io(b)) => {
                assert_eq!(a.kind(), b.kind());
                assert_eq!(a.to_string(), b.to_string());
            }
            (CoreError::InvalidEncoding(a), CoreError::InvalidEncoding(b)) => {
                assert_eq!(a, b)
            }
            (CoreError::Cancelled, CoreError::Cancelled) => {}
            (CoreError::InvalidLog(a), CoreError::InvalidLog(b)) => assert_eq!(a, b),
            (CoreError::InvalidData(a), CoreError::InvalidData(b)) => assert_eq!(a, b),
            (CoreError::InvalidPattern(a), CoreError::InvalidPattern(b)) => assert_eq!(a, b),
            (CoreError::AppendConflict(a), CoreError::AppendConflict(b)) => assert_eq!(a, b),
            other => panic!("error variant mismatch: {other:?}"),
        }
    }

    fn assert_open_matches_legacy(
        path: &Path,
        source_path: &Path,
        compressed: bool,
        requested: Option<&str>,
        generation: u64,
    ) {
        let legacy = legacy_open_for_compare(path, source_path, compressed, requested, generation);
        let actual = SourceFile::open_validated(
            path,
            source_path,
            compressed,
            requested,
            generation,
            None,
            None,
        );
        match (legacy, actual) {
            (Ok((expected_inspection, expected_source)), Ok(opened)) => {
                assert_eq!(opened.inspection, expected_inspection);
                assert_source_eq(&opened.source, &expected_source);
            }
            (Err(expected), Err(error)) => assert_core_error_eq(&error, &expected),
            (expected, actual) => panic!(
                "open_validated outcome mismatch: legacy_ok={} actual_ok={}",
                expected.is_ok(),
                actual.is_ok()
            ),
        }
    }

    #[test]
    fn open_validated_matches_legacy_across_encodings_and_boundaries() {
        let block = BLOCK_BYTES as usize;
        let gbk = encoding_rs::GBK
            .encode("2026-12-31 10:00:00 ERROR 中文日志\r\n第二行\n")
            .0
            .into_owned();
        let mut utf16_le = b"\xff\xfe".to_vec();
        for unit in "alpha\r\n中文\n".encode_utf16() {
            utf16_le.extend_from_slice(&unit.to_le_bytes());
        }
        let mut utf16_be = b"\xfe\xff".to_vec();
        for unit in "alpha\r\n中文\n".encode_utf16() {
            utf16_be.extend_from_slice(&unit.to_be_bytes());
        }
        let win1252 = encoding_rs::WINDOWS_1252
            .encode("café naïve résumé\r\nüber straße\n")
            .0
            .into_owned();
        let mut cjk_cross = vec![b'x'; block - 1];
        cjk_cross.extend_from_slice("中\n日志\r\n".as_bytes());
        cjk_cross.extend_from_slice(&vec![b'y'; block + 3]);
        cjk_cross.extend_from_slice("中文\n".as_bytes());

        let cases: Vec<(&str, Vec<u8>, Option<&str>)> = vec![
            ("empty", Vec::new(), None),
            ("empty-auto", Vec::new(), Some("auto")),
            ("empty-string", Vec::new(), Some("")),
            ("bom-only", b"\xef\xbb\xbf".to_vec(), None),
            ("ascii-lf", b"alpha\nbeta\n".to_vec(), None),
            ("ascii-crlf-noeol", b"alpha\r\nbeta".to_vec(), None),
            ("utf8-bom", b"\xef\xbb\xbfhello\nworld\n".to_vec(), None),
            ("utf8-bom-explicit", b"\xef\xbb\xbfhello\nworld\n".to_vec(), Some("UTF8")),
            (
                "cjk-preview",
                format!("{}\n第二行\n", "中".repeat(5000)).into_bytes(),
                None,
            ),
            ("gbk-auto", gbk.clone(), None),
            ("gbk-explicit", gbk.clone(), Some("cp936")),
            ("utf16le", utf16_le, None),
            ("utf16be", utf16_be, None),
            ("win1252", win1252, None),
            ("invalid-utf8-auto", b"alpha\nbad \x81 line\n".to_vec(), None),
            (
                "invalid-utf8-explicit",
                b"alpha\nbad \x81 line\n".to_vec(),
                Some("utf-8"),
            ),
            ("mismatch-gbk-as-utf8", gbk.clone(), Some("utf-8")),
            ("binary-signature", b"GIF87a binary payload\n".to_vec(), None),
            (
                "binary-elf",
                b"\x7fELF\x02\x01\x01\x00\x00\x00\x00\x00".to_vec(),
                None,
            ),
            (
                "nul-and-invalid",
                b"ok\nbad \x81 line\x00\n".to_vec(),
                Some("utf-8"),
            ),
            ("unsupported", b"hello\n".to_vec(), Some("not-an-encoding")),
            (
                "checkpoint-exact-eof",
                [vec![b'a'; block - 1], b"\n".to_vec()].concat(),
                None,
            ),
            (
                "checkpoint-threshold-plus-tail",
                [vec![b'a'; block - 1], b"\ntail\n".to_vec()].concat(),
                None,
            ),
            (
                "checkpoint-same-vector-multi-newline",
                [
                    vec![b'a'; block - 4],
                    b"\n\n\n\ntail\n".to_vec(),
                ]
                .concat(),
                None,
            ),
            (
                "long-line-multi-block",
                [vec![b'a'; block * 2 + 17], b"\nshort\n".to_vec()].concat(),
                None,
            ),
            ("cjk-cross-block", cjk_cross, None),
        ];
        for (name, bytes, requested) in &cases {
            let file = temp_file(bytes);
            assert_open_matches_legacy(
                file.path(),
                file.path(),
                false,
                *requested,
                7,
            );
            // 有内容时顺带验证 SourceFile 目录本身与 LineIndex::build 一致
            if let Ok(opened) = SourceFile::open_validated(
                file.path(),
                file.path(),
                false,
                *requested,
                7,
                None,
                None,
            ) {
                let expected = LineIndex::build(&bytes, &opened.source.encoding);
                assert_line_index_eq(&opened.source.index, &expected);
                let _ = name;
            }
        }
    }

    #[test]
    fn open_validated_preserves_raw_paths_and_canonical_snapshot() {
        let dir = tempfile::tempdir().unwrap();
        let sub = dir.path().join("sub");
        std::fs::create_dir(&sub).unwrap();
        let target = dir.path().join("target.log");
        std::fs::write(&target, b"alpha\nbeta\n").unwrap();
        let noncanonical = sub.join("..").join("target.log");
        assert!(noncanonical.to_string_lossy().contains(".."));
        let legacy = legacy_open_for_compare(
            &noncanonical,
            &target,
            false,
            None,
            3,
        )
        .unwrap();
        let opened = SourceFile::open_validated(
            &noncanonical,
            &target,
            false,
            None,
            3,
            None,
            None,
        )
        .unwrap();
        assert_eq!(opened.inspection, legacy.0);
        assert_eq!(opened.source.path, noncanonical);
        assert_eq!(opened.source.source_path, target);
        assert_source_eq(&opened.source, &legacy.1);

        let invalid_target = dir.path().join("invalid.log");
        std::fs::write(&invalid_target, b"bad \x81 byte\n").unwrap();
        let canonical_invalid = std::fs::canonicalize(&invalid_target).unwrap();
        let expected_err = match legacy_open_for_compare(
            &invalid_target,
            &invalid_target,
            false,
            Some("utf-8"),
            4,
        ) {
            Err(error) => error,
            Ok(_) => panic!("legacy invalid file must fail"),
        };
        let actual_err = match SourceFile::open_validated(
            &invalid_target,
            &invalid_target,
            false,
            Some("utf-8"),
            4,
            None,
            None,
        ) {
            Err(error) => error,
            Ok(_) => panic!("open_validated invalid file must fail"),
        };
        assert_core_error_eq(&actual_err, &expected_err);
        match actual_err {
            CoreError::InvalidLog(inspection) => {
                assert_eq!(
                    inspection.snapshot.as_ref().unwrap().path,
                    canonical_invalid.to_string_lossy()
                );
            }
            other => panic!("unexpected error: {other:?}"),
        }

        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;
            let link = dir.path().join("link.log");
            symlink(&target, &link).unwrap();
            let legacy = legacy_open_for_compare(&link, &link, false, None, 5).unwrap();
            let opened =
                SourceFile::open_validated(&link, &link, false, None, 5, None, None).unwrap();
            assert_eq!(opened.inspection, legacy.0);
            assert_eq!(opened.source.path, link);
            assert_eq!(opened.source.source_path, link);
            assert_source_eq(&opened.source, &legacy.1);
        }

        let compressed_source = dir.path().join("original.log.gz");
        let legacy = legacy_open_for_compare(
            &noncanonical,
            &compressed_source,
            true,
            None,
            6,
        )
        .unwrap();
        let opened = SourceFile::open_validated(
            &noncanonical,
            &compressed_source,
            true,
            None,
            6,
            None,
            None,
        )
        .unwrap();
        assert_eq!(opened.inspection, legacy.0);
        assert!(opened.source.compressed);
        assert_eq!(opened.source.path, noncanonical);
        assert_eq!(opened.source.source_path, compressed_source);
        assert_source_eq(&opened.source, &legacy.1);
    }

    fn capture_legacy_progress(
        path: &Path,
        requested: Option<&str>,
    ) -> (
        Vec<u32>,
        Result<crate::text_validation::TextInspection, crate::text_validation::ValidationError>,
    ) {
        let calls = std::cell::RefCell::new(Vec::new());
        let result = crate::text_validation::validate_log_file_with_progress(
            path,
            requested,
            Some(&|percent| calls.borrow_mut().push(percent)),
        );
        (calls.into_inner(), result)
    }

    fn capture_open_progress(
        path: &Path,
        requested: Option<&str>,
    ) -> (Vec<u32>, Result<ValidatedSource, CoreError>) {
        let calls = std::cell::RefCell::new(Vec::new());
        let result = SourceFile::open_validated(
            path,
            path,
            false,
            requested,
            11,
            Some(&|percent| calls.borrow_mut().push(percent)),
            None,
        );
        (calls.into_inner(), result)
    }

    #[test]
    fn open_validated_progress_sequences_equal_legacy_exactly() {
        let block = BLOCK_BYTES as usize;
        let mut exact_block = vec![b'a'; block - 1];
        exact_block.push(b'\n');
        let mut block_plus_one = vec![b'a'; block];
        block_plus_one.push(b'\n');
        let mut multi_tail = Vec::new();
        while multi_tail.len() < block * 2 + 12345 {
            multi_tail.extend_from_slice(b"line payload\r\n");
        }
        let mut cjk_cross = vec![b'x'; block - 1];
        cjk_cross.extend_from_slice("中\n日志\n".as_bytes());
        cjk_cross.extend_from_slice(&vec![b'y'; block + 5]);
        let gbk = encoding_rs::GBK
            .encode("错误日志\nsecond line\n")
            .0
            .into_owned();
        let mut utf16_le = b"\xff\xfe".to_vec();
        for unit in "alpha\n中文\n".encode_utf16() {
            utf16_le.extend_from_slice(&unit.to_le_bytes());
        }
        let cases: Vec<(&str, Vec<u8>, Option<&str>)> = vec![
            ("empty", Vec::new(), None),
            ("bom-only", b"\xef\xbb\xbf".to_vec(), None),
            ("small", b"alpha\nbeta\n".to_vec(), None),
            ("exact-block", exact_block, None),
            ("block-plus-one", block_plus_one, None),
            ("multi-tail", multi_tail, None),
            ("cjk-cross", cjk_cross, None),
            ("invalid-explicit", b"bad \x81 line\n".to_vec(), Some("utf-8")),
            ("invalid-auto", b"alpha\nbad \x81 line\n".to_vec(), None),
            ("binary", b"GIF87a binary\n".to_vec(), None),
            ("gbk", gbk.clone(), None),
            ("mismatch", gbk, Some("utf-8")),
            ("utf16le", utf16_le, None),
            ("unsupported", b"alpha\n".to_vec(), Some("not-an-encoding")),
        ];
        for (name, bytes, requested) in &cases {
            let file = temp_file(bytes);
            let (legacy_calls, legacy_result) = capture_legacy_progress(file.path(), *requested);
            let (new_calls, new_result) = capture_open_progress(file.path(), *requested);
            assert_eq!(
                new_calls, legacy_calls,
                "progress sequence mismatch for {name}: new={new_calls:?} legacy={legacy_calls:?}"
            );
            assert!(
                new_calls.windows(2).all(|pair| pair[0] <= pair[1]) && new_calls.iter().all(|v| *v <= 100),
                "progress must be monotonic and <=100 for {name}: {new_calls:?}"
            );
            match (legacy_result, new_result) {
                (Ok(expected), Ok(opened)) => assert_eq!(opened.inspection, expected),
                (Ok(expected), Err(CoreError::InvalidLog(actual))) => {
                    assert_eq!(expected.status == "valid", false);
                    assert_eq!(*actual, expected);
                }
                (Err(_), Err(error)) => {
                    // 错误映射由其它对拍测试覆盖，此处仅确认两者都失败且无成功结果。
                    assert!(matches!(
                        error,
                        CoreError::Io(_)
                            | CoreError::InvalidEncoding(_)
                            | CoreError::Cancelled
                    ));
                }
                (legacy_res, new_res) => panic!(
                    "result mismatch for {name}: legacy_ok={} new_ok={}",
                    legacy_res.is_ok(),
                    new_res.is_ok()
                ),
            }
        }
        // 缺失路径在发出任何进度回调前失败
        let missing = tempfile::tempdir().unwrap().path().join("missing.log");
        let (legacy_calls, _) = capture_legacy_progress(&missing, None);
        let (new_calls, new_result) = capture_open_progress(&missing, None);
        assert_eq!(new_calls, legacy_calls);
        assert!(matches!(new_result, Err(CoreError::Io(_))));
    }

    #[test]
    fn open_validated_cancel_and_readonly_probe() {
        let block = BLOCK_BYTES as usize;
        let mut bytes = Vec::with_capacity(block * 3);
        while bytes.len() < block * 3 {
            bytes.extend_from_slice(b"line data\n");
        }
        let file = temp_file(&bytes);

        let pre_cancelled = SourceFile::open_validated(
            file.path(),
            file.path(),
            false,
            None,
            1,
            None,
            Some(&|| true),
        );
        assert!(matches!(pre_cancelled, Err(CoreError::Cancelled)));

        let checks = std::sync::atomic::AtomicUsize::new(0);
        use std::sync::atomic::Ordering;
        let mid_cancel = || checks.fetch_add(1, Ordering::SeqCst) >= 1;
        let cancelled = SourceFile::open_validated(
            file.path(),
            file.path(),
            false,
            None,
            2,
            None,
            Some(&mid_cancel),
        );
        assert!(matches!(cancelled, Err(CoreError::Cancelled)));
        assert!(checks.load(Ordering::SeqCst) >= 2);

        let progress = std::cell::RefCell::new(Vec::new());
        let checks_with_progress = std::sync::atomic::AtomicUsize::new(0);
        let cancel_with_progress = || checks_with_progress.fetch_add(1, Ordering::SeqCst) >= 1;
        let cancelled_with_progress = SourceFile::open_validated(
            file.path(),
            file.path(),
            false,
            None,
            3,
            Some(&|percent| progress.borrow_mut().push(percent)),
            Some(&cancel_with_progress),
        );
        assert!(matches!(
            cancelled_with_progress,
            Err(CoreError::Cancelled)
        ));
        assert_eq!(
            progress.into_inner(),
            vec![0],
            "取消后不得再调用进度回调"
        );

        let inspect_cancel = crate::text_validation::inspect_log_file(
            file.path(),
            None,
            Some(&|| true),
        );
        assert!(matches!(
            inspect_cancel,
            Err(crate::text_validation::ValidationError::Cancelled)
        ));

        test_probe::reset();
        let inspection =
            crate::text_validation::inspect_log_file(file.path(), None, None).unwrap();
        assert_eq!(inspection.status, "valid");
        assert_eq!(
            test_probe::count(),
            0,
            "inspect_log_file 只读检查不得构建索引观察者"
        );
        test_probe::reset();
        let opened = SourceFile::open_validated(
            file.path(),
            file.path(),
            false,
            None,
            3,
            None,
            None,
        )
        .unwrap();
        assert_eq!(opened.source.line_count(), (bytes.iter().filter(|b| **b == b'\n').count()) as u64);
        assert!(
            test_probe::count() > 0,
            "单趟合法 UTF-8 打开必须激活索引观察者"
        );
    }

    fn serial_latest_timestamp_reference(
        source: &SourceFile,
        from_line: u64,
    ) -> Option<chrono::NaiveDateTime> {
        let lines = if from_line == 0 {
            Some(RawLineIter::from_start(&source.index, source.data()))
        } else {
            RawLineIter::from_line(&source.index, source.data(), from_line)
        };
        let mut latest: Option<chrono::NaiveDateTime> = None;
        if let Some(mut lines) = lines {
            while let Some((_, bytes)) = lines.next() {
                let text = source.decode_cow(bytes);
                if let Some(ts) = crate::time_index::parse_time_for_filter(&text, "auto") {
                    if latest.map(|value| ts > value).unwrap_or(true) {
                        latest = Some(ts);
                    }
                }
            }
        }
        latest
    }

    fn incremental_start_line(old: &SourceFile) -> u64 {
        if old.line_count() > 0 && !old.data().ends_with(old.index.line_break) {
            old.line_count().saturating_sub(1)
        } else {
            old.line_count()
        }
    }

    fn serial_latest_timestamp_from(
        old_source: &SourceFile,
        new_source: &SourceFile,
        start_line: u64,
    ) -> Option<Option<chrono::NaiveDateTime>> {
        let old_cached = old_source.latest_timestamp.get()?;
        let mut latest = *old_cached;
        if let Some(ts) = serial_latest_timestamp_reference(new_source, start_line) {
            if latest.map(|value| ts > value).unwrap_or(true) {
                latest = Some(ts);
            }
        }
        Some(latest)
    }

    fn build_multiblock_text(
        prefix: &str,
        line_count: usize,
        ts_step: usize,
        sep: &str,
    ) -> String {
        let mut out = String::new();
        for i in 0..line_count {
            if ts_step > 0 && i % ts_step == 0 {
                let tick = i / ts_step;
                let day = 1 + (tick / 86_400) % 28;
                let hour = (tick / 3_600) % 24;
                let minute = (tick / 60) % 60;
                let second = tick % 60;
                out.push_str(&format!(
                    "2026-01-{day:02} {hour:02}:{minute:02}:{second:02} {prefix} row={i} payload=abcdefghij{sep}"
                ));
            } else {
                out.push_str(&format!(
                    "{prefix} row={i} payload=abcdefghijklmnop{sep}"
                ));
            }
        }
        out
    }

    fn encode_text(text: &str, encoding: &str) -> Vec<u8> {
        match encoding {
            "utf-8" => text.as_bytes().to_vec(),
            "gbk" => {
                let (encoded, _, had_errors) = encoding_rs::GBK.encode(text);
                assert!(!had_errors, "GBK 测试文本必须可无损编码");
                encoded.into_owned()
            }
            "utf-16-le" => {
                let mut out = Vec::new();
                for unit in text.encode_utf16() {
                    out.extend_from_slice(&unit.to_le_bytes());
                }
                out
            }
            "utf-16-be" => {
                let mut out = Vec::new();
                for unit in text.encode_utf16() {
                    out.extend_from_slice(&unit.to_be_bytes());
                }
                out
            }
            other => panic!("unsupported test encoding: {other}"),
        }
    }

    fn append_to_file(path: &Path, bytes: &[u8]) {
        let mut handle = std::fs::OpenOptions::new()
            .append(true)
            .open(path)
            .unwrap();
        handle.write_all(bytes).unwrap();
        handle.flush().unwrap();
    }

    #[test]
    fn latest_timestamp_parallel_matches_serial_baseline_across_blocks_and_encodings() {
        let text = build_multiblock_text("utf8", 60_000, 11, "\n");
        assert!(
            text.len() > (BLOCK_BYTES as usize) * 2,
            "fixture 必须跨越多个 1MiB 稀疏块: {}",
            text.len()
        );
        let source = SourceFile::from_memory(
            "multi-utf8.log",
            text.into_bytes(),
            Some("utf-8"),
            1,
        )
        .unwrap();
        assert!(source.index.checkpoints.len() >= 3);
        let expected = serial_latest_timestamp_reference(&source, 0);
        assert!(expected.is_some());
        assert_eq!(source.latest_timestamp(), expected);
        assert_eq!(source.scan_latest_timestamp_from(0), expected);
        let line_count = source.line_count();
        for from_line in [
            0,
            1,
            1_000,
            line_count / 2,
            line_count - 1,
            line_count,
            line_count + 10,
        ] {
            assert_eq!(
                source.scan_latest_timestamp_from(from_line),
                serial_latest_timestamp_reference(&source, from_line),
                "from_line={from_line}"
            );
        }

        // CRLF + UTF-8 BOM
        let text_crlf = build_multiblock_text("utf8crlf", 40_000, 3, "\r\n");
        let mut bom_crlf = b"\xef\xbb\xbf".to_vec();
        bom_crlf.extend_from_slice(text_crlf.as_bytes());
        let source_crlf =
            SourceFile::from_memory("bom-crlf.log", bom_crlf, None, 2).unwrap();
        assert_eq!(source_crlf.encoding, "utf-8");
        assert_eq!(
            source_crlf.latest_timestamp(),
            serial_latest_timestamp_reference(&source_crlf, 0)
        );

        // GBK + CRLF（中文内容）
        let text_gbk = build_multiblock_text("中文日志", 40_000, 7, "\r\n");
        let source_gbk = SourceFile::from_memory(
            "gbk.log",
            encode_text(&text_gbk, "gbk"),
            Some("gbk"),
            3,
        )
        .unwrap();
        assert_eq!(
            source_gbk.latest_timestamp(),
            serial_latest_timestamp_reference(&source_gbk, 0)
        );

        // UTF-16 LE/BE + BOM + CRLF
        for (encoding, bom) in [
            ("utf-16-le", b"\xff\xfe".as_slice()),
            ("utf-16-be", b"\xfe\xff".as_slice()),
        ] {
            let text_utf16 = build_multiblock_text("中文 utf16", 36_000, 5, "\r\n");
            let mut bytes = bom.to_vec();
            bytes.extend_from_slice(&encode_text(&text_utf16, encoding));
            let source_utf16 =
                SourceFile::from_memory("utf16.log", bytes, None, 4).unwrap();
            assert_eq!(source_utf16.encoding, encoding);
            let expected_utf16 = serial_latest_timestamp_reference(&source_utf16, 0);
            assert!(expected_utf16.is_some());
            assert_eq!(source_utf16.latest_timestamp(), expected_utf16);
            assert_eq!(
                source_utf16.scan_latest_timestamp_from(0),
                expected_utf16
            );
        }

        // 超长行（>1MiB）不被块边界切开
        let mut long_line = String::from("2026-01-01 10:00:00 INFO ");
        long_line.push_str(&"x".repeat(1_300_000));
        long_line.push_str("\n2026-01-02 11:00:00 INFO tail\n");
        let source_long = SourceFile::from_memory(
            "long.log",
            long_line.into_bytes(),
            Some("utf-8"),
            5,
        )
        .unwrap();
        assert_eq!(
            source_long.latest_timestamp(),
            serial_latest_timestamp_reference(&source_long, 0)
        );
        assert_eq!(
            source_long.latest_timestamp().map(|t| t.to_string()).as_deref(),
            Some("2026-01-02 11:00:00")
        );

        // 空 / 仅 BOM / 无时间戳 / 非法日期
        let empty = SourceFile::from_memory("empty.log", Vec::new(), None, 6).unwrap();
        assert_eq!(empty.latest_timestamp(), None);
        assert_eq!(empty.scan_latest_timestamp_from(0), None);
        let bom_only =
            SourceFile::from_memory("bom.log", b"\xef\xbb\xbf".to_vec(), None, 7).unwrap();
        assert_eq!(bom_only.line_count(), 0);
        assert_eq!(bom_only.latest_timestamp(), None);
        let no_ts_text = build_multiblock_text("no_ts", 30_000, 0, "\n");
        let no_ts = SourceFile::from_memory(
            "no-ts.log",
            no_ts_text.into_bytes(),
            Some("utf-8"),
            8,
        )
        .unwrap();
        assert_eq!(no_ts.latest_timestamp(), None);
        let invalid_dates = SourceFile::from_memory(
            "invalid.log",
            b"2026-13-40 99:99:99 bad\n9999-99-99T99:99:99Z bad\n".to_vec(),
            Some("utf-8"),
            9,
        )
        .unwrap();
        assert_eq!(invalid_dates.latest_timestamp(), None);

        // 混合格式与既有四模式解析语义不变
        use crate::time_index::parse_time_for_filter;
        let mixed = concat!(
            "2026-01-01T10:00:00Z ISO line\n",
            "2026-01-03 04:05:06,789 standard line\n",
            "01/02/2026 03:04:05 US line\n",
            "10:20:30 time-only line\n",
            "1767225600 unix line\n",
            "2026-01-04T00:00:00Z max ISO line\n"
        );
        let mixed_source = SourceFile::from_memory(
            "mixed.log",
            mixed.as_bytes().to_vec(),
            Some("utf-8"),
            10,
        )
        .unwrap();
        assert_eq!(
            mixed_source.latest_timestamp(),
            serial_latest_timestamp_reference(&mixed_source, 0)
        );
        assert_eq!(
            mixed_source.latest_timestamp().map(|t| t.to_string()).as_deref(),
            Some("2026-01-04 00:00:00")
        );
        assert!(parse_time_for_filter("2026-01-01T10:00:00Z ISO", "iso").is_some());
        assert!(parse_time_for_filter("2026-01-03 04:05:06,789 standard", "iso").is_none());
        assert!(parse_time_for_filter("2026-01-03 04:05:06,789 standard", "standard").is_some());
        assert!(parse_time_for_filter("1767225600 unix", "unix").is_some());
        assert!(parse_time_for_filter("1767225600 unix", "standard").is_none());
    }

    #[test]
    fn open_incremental_latest_timestamp_matches_serial_suffix_scan_across_cases() {
        let cases: &[(&[u8], &[u8], bool)] = &[
            (
                b"2026-01-01 10:00:00 alpha\n2026-01-01 11:00:00 beta\n",
                b"2026-01-01 12:00:00 newer\n",
                true,
            ),
            (
                b"2026-01-01 10:00:00 alpha\n2026-01-01 11:00:00 beta\n",
                b"2026-01-01 09:00:00 older\n",
                true,
            ),
            (
                b"2026-01-01 10:00:00 alpha\nplain last line",
                b" 2026-01-01 12:30:00",
                true,
            ),
            (
                b"2026-01-01 10:00:00 alpha\n",
                b"\n",
                true,
            ),
            (
                b"2026-01-01 10:00:00 alpha\n",
                b"\n\n",
                true,
            ),
            (
                b"2026-01-01 10:00:00 last without newline",
                b"\n",
                true,
            ),
            (
                b"plain a\nplain b\n",
                b"2026-01-01 12:00:00 new ts\n",
                true,
            ),
            (
                b"plain a\nplain b\n",
                b"still plain\n",
                true,
            ),
            (
                b"2026-01-01 10:00:00 alpha\nplain last",
                b" 2026-01-01 12:30:00",
                false,
            ),
            (
                b"plain a\nplain b\n",
                b"2026-01-01 12:00:00 ts\n",
                false,
            ),
        ];
        for (index, (old_bytes, append_bytes, init_old)) in cases.iter().enumerate() {
            let file = temp_file(old_bytes);
            let old = SourceFile::open(file.path(), file.path(), false, None, 1).unwrap();
            if *init_old {
                assert_eq!(
                    old.latest_timestamp(),
                    serial_latest_timestamp_reference(&old, 0),
                    "case {index} old baseline"
                );
            } else {
                assert!(old.latest_timestamp.get().is_none(), "case {index} old 未初始化");
            }
            append_to_file(file.path(), append_bytes);
            let (newer, touched) =
                SourceFile::open_incremental(&old, None, 2).unwrap();
            let expected_touched =
                old.line_count() > 0 && !old.data().ends_with(old.index.line_break);
            assert_eq!(touched, expected_touched, "case {index}");
            let start_line = incremental_start_line(&old);
            if *init_old {
                assert!(
                    newer.latest_timestamp.get().is_some(),
                    "case {index} 旧缓存已初始化应延续到新源"
                );
                assert_eq!(
                    serial_latest_timestamp_from(&old, &newer, start_line),
                    Some(newer.latest_timestamp()),
                    "case {index} 后缀串行参考对拍"
                );
            } else {
                assert!(
                    newer.latest_timestamp.get().is_none(),
                    "case {index} 旧缓存未初始化不得提前扫描/填充新源缓存"
                );
            }
            assert_eq!(
                newer.latest_timestamp(),
                serial_latest_timestamp_reference(&newer, 0),
                "case {index} 全量串行参考对拍"
            );
        }

        // 无追加（size <= old.size）与截断拒绝
        let file = temp_file(b"2026-01-01 10:00:00 alpha\n");
        let old = SourceFile::open(file.path(), file.path(), false, None, 1).unwrap();
        assert_eq!(
            old.latest_timestamp().map(|t| t.to_string()).as_deref(),
            Some("2026-01-01 10:00:00")
        );
        assert!(matches!(
            SourceFile::open_incremental(&old, None, 2),
            Err(CoreError::InvalidData(_))
        ));
        std::fs::write(file.path(), b"trunc").unwrap();
        assert!(matches!(
            SourceFile::open_incremental(&old, None, 2),
            Err(CoreError::InvalidData(_))
        ));

        // 同 inode 前缀改写且更大 → AppendConflict，重建源空缓存
        let file = temp_file(b"2026-01-01 10:00:00 alpha\n");
        let old = SourceFile::open(file.path(), file.path(), false, None, 1).unwrap();
        assert!(old.latest_timestamp().is_some());
        std::fs::write(
            file.path(),
            b"2025-12-31 10:00:00 rewritten prefix\n2026-01-05 12:00:00 tail\n",
        )
        .unwrap();
        assert!(matches!(
            SourceFile::open_incremental(&old, None, 2),
            Err(CoreError::AppendConflict(_))
        ));
        let rebuilt = SourceFile::open(file.path(), file.path(), false, None, 3).unwrap();
        assert!(rebuilt.latest_timestamp.get().is_none());
        assert_eq!(
            rebuilt.latest_timestamp(),
            serial_latest_timestamp_reference(&rebuilt, 0)
        );
        assert_eq!(
            rebuilt.latest_timestamp().map(|t| t.to_string()).as_deref(),
            Some("2026-01-05 12:00:00")
        );
    }

    #[test]
    fn latest_timestamp_cutoff_view_reindex_and_open_paths_keep_cache_semantics() {
        let text = "2026-01-01 10:00:00 alpha\n2026-01-02 11:00:00 beta\n2026-01-03 12:00:00 gamma\n";
        let source =
            SourceFile::from_memory("cutoff.log", text.as_bytes().to_vec(), Some("utf-8"), 1)
                .unwrap();
        assert_eq!(
            source.latest_timestamp().map(|t| t.to_string()).as_deref(),
            Some("2026-01-03 12:00:00")
        );
        let first_end = text.find('\n').unwrap() + 1;
        let middle = first_end + 5;
        let view = source.cutoff_view(middle as u64, 2);
        assert!(view.latest_timestamp.get().is_none(), "cutoff_view 不继承父缓存");
        assert_eq!(
            view.latest_timestamp(),
            serial_latest_timestamp_reference(&view, 0)
        );
        assert_eq!(
            view.latest_timestamp().map(|t| t.to_string()).as_deref(),
            Some("2026-01-01 10:00:00")
        );

        // reindex_with_encoding 切换编码后必须重算（旧缓存不得残留）
        let utf16_text = "2026-01-01 10:00:00 中文日志\n2026-01-02 11:00:00 结束\n";
        let mut utf16_bytes = b"\xff\xfe".to_vec();
        utf16_bytes.extend_from_slice(&encode_text(utf16_text, "utf-16-le"));
        let mut file = temp_file(&utf16_bytes);
        let mut wrong = SourceFile::open(file.path(), file.path(), false, Some("utf-8"), 3)
            .unwrap();
        let before = wrong.latest_timestamp();
        assert_eq!(before, serial_latest_timestamp_reference(&wrong, 0));
        wrong.reindex_with_encoding(Some("utf-16-le")).unwrap();
        assert!(wrong.latest_timestamp.get().is_none(), "reindex 清空缓存");
        assert_eq!(
            wrong.latest_timestamp().map(|t| t.to_string()).as_deref(),
            Some("2026-01-02 11:00:00")
        );
        assert_eq!(
            wrong.latest_timestamp(),
            serial_latest_timestamp_reference(&wrong, 0)
        );

        // from_memory / open / open_validated 各路径一致且空缓存起始
        let from_mem = SourceFile::from_memory(
            "mem.log",
            utf16_text.as_bytes().to_vec(),
            Some("utf-8"),
            4,
        )
        .unwrap();
        assert!(from_mem.latest_timestamp.get().is_none());
        assert_eq!(
            from_mem.latest_timestamp(),
            serial_latest_timestamp_reference(&from_mem, 0)
        );
        file.as_file_mut().seek(std::io::SeekFrom::Start(0)).unwrap();
        let opened = SourceFile::open(file.path(), file.path(), false, Some("utf-16-le"), 5)
            .unwrap();
        assert!(opened.latest_timestamp.get().is_none());
        assert_eq!(
            opened.latest_timestamp().map(|t| t.to_string()).as_deref(),
            Some("2026-01-02 11:00:00")
        );
        let valid_file = temp_file(text.as_bytes());
        let validated = SourceFile::open_validated(
            valid_file.path(),
            valid_file.path(),
            false,
            None,
            6,
            None,
            None,
        )
        .unwrap()
        .source;
        assert!(
            validated.latest_timestamp.get().is_none(),
            "open_validated 快路径必须继承空 OnceLock 缓存"
        );
        assert_eq!(
            validated.latest_timestamp().map(|t| t.to_string()).as_deref(),
            Some("2026-01-03 12:00:00")
        );
    }

    #[test]
    fn latest_timestamp_concurrent_initialization_is_single_and_cached() {
        use std::sync::{Arc, Barrier};
        let text = build_multiblock_text("concurrent", 32_000, 9, "\n");
        let source = Arc::new(
            SourceFile::from_memory(
                "concurrent.log",
                text.into_bytes(),
                Some("utf-8"),
                1,
            )
            .unwrap(),
        );
        let expected = serial_latest_timestamp_reference(&source, 0);
        let ptr = source.data().as_ptr() as usize;
        latest_scan_probe::reset(ptr);
        let barrier = Arc::new(Barrier::new(8));
        let handles: Vec<_> = (0..8)
            .map(|_| {
                let source = source.clone();
                let barrier = barrier.clone();
                std::thread::spawn(move || {
                    barrier.wait();
                    source.latest_timestamp()
                })
            })
            .collect();
        for handle in handles {
            assert_eq!(handle.join().unwrap(), expected);
        }
        assert_eq!(latest_scan_probe::init_calls(ptr), 1, "并发首次调用只初始化一次");
        let (from_line, scanned) = latest_scan_probe::last_scan(ptr).unwrap();
        assert_eq!(from_line, 0);
        assert_eq!(scanned, source.line_count(), "初始化应扫描全部行一次");
        for _ in 0..3 {
            assert_eq!(source.latest_timestamp(), expected);
        }
        assert_eq!(latest_scan_probe::init_calls(ptr), 1);
        assert!(source.latest_timestamp.get().is_some());
    }

    #[test]
    fn latest_timestamp_incremental_scan_count_proves_suffix_only() {
        let old_text = build_multiblock_text("incr", 60_000, 13, "\n");
        assert!(old_text.len() > (BLOCK_BYTES as usize) * 2);
        let file = temp_file(old_text.as_bytes());
        let old = SourceFile::open(file.path(), file.path(), false, None, 1).unwrap();
        assert_eq!(
            old.latest_timestamp(),
            serial_latest_timestamp_reference(&old, 0)
        );
        let old_lines = old.line_count();
        append_to_file(
            file.path(),
            b"2026-02-01 00:00:01 suffix new line\n2026-02-01 00:00:02 suffix two\n",
        );
        let (newer, touched) = SourceFile::open_incremental(&old, None, 2).unwrap();
        assert!(!touched, "旧文件以换行结尾时追加不应触碰最后一行");
        let start_line = incremental_start_line(&old);
        assert_eq!(start_line, old_lines);
        let ptr = newer.data().as_ptr() as usize;
        // open_incremental 在旧缓存已初始化时已执行后缀扫描并 set 缓存
        let (from_line, scanned) = latest_scan_probe::last_scan(ptr)
            .expect("open_incremental 后缀扫描必须经过计数助手");
        assert_eq!(from_line, start_line);
        let suffix_lines = newer.line_count() - start_line;
        assert_eq!(scanned, suffix_lines, "只扫描后缀新增行");
        assert!(scanned * 10 < newer.line_count(), "不得回退为全量扫描");
        assert!(newer.latest_timestamp.get().is_some());
        assert_eq!(
            serial_latest_timestamp_from(&old, &newer, start_line),
            Some(newer.latest_timestamp())
        );
        assert_eq!(
            newer.latest_timestamp().map(|t| t.to_string()).as_deref(),
            Some("2026-02-01 00:00:02")
        );
        // 缓存命中不重复扫描
        let before = latest_scan_probe::last_scan(ptr);
        assert_eq!(newer.latest_timestamp(), serial_latest_timestamp_reference(&newer, 0));
        assert_eq!(latest_scan_probe::last_scan(ptr), before);
        assert_eq!(scanned, suffix_lines);
    }

    #[test]
    fn latest_timestamp_worker_limits_and_nested_install_are_safe() {
        use std::sync::mpsc;
        use std::time::Duration;
        static WORKER_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _guard = WORKER_LOCK.lock().unwrap_or_else(|p| p.into_inner());
        let text = build_multiblock_text("workers", 30_000, 7, "\n");
        let reference_source = SourceFile::from_memory(
            "workers-ref.log",
            text.as_bytes().to_vec(),
            Some("utf-8"),
            1,
        )
        .unwrap();
        let expected = serial_latest_timestamp_reference(&reference_source, 0);

        let result = (|| -> Result<(), String> {
            for workers in [1usize, 2, 4, 16] {
                crate::parallel::configure_worker_limit(workers).map_err(|e| e.to_string())?;
                let source = SourceFile::from_memory(
                    "workers.log",
                    text.as_bytes().to_vec(),
                    Some("utf-8"),
                    2,
                )
                .unwrap();
                assert_eq!(source.latest_timestamp(), expected, "worker={workers}");
            }
            for workers in [1usize, 2, 4] {
                crate::parallel::configure_worker_limit(workers).map_err(|e| e.to_string())?;
                let direct_source = SourceFile::from_memory(
                    "direct.log",
                    text.as_bytes().to_vec(),
                    Some("utf-8"),
                    3,
                )
                .unwrap();
                let direct = direct_source.latest_timestamp();
                assert_eq!(direct, expected);
                let nested_source = std::sync::Arc::new(
                    SourceFile::from_memory(
                        "nested.log",
                        text.as_bytes().to_vec(),
                        Some("utf-8"),
                        4,
                    )
                    .unwrap(),
                );
                let (tx, rx) = mpsc::channel();
                let nested_clone = nested_source.clone();
                let handle = std::thread::spawn(move || {
                    let result = crate::parallel::install(|| nested_clone.latest_timestamp());
                    let cached = crate::parallel::install(|| nested_clone.latest_timestamp());
                    let _ = tx.send((result, cached));
                });
                let (nested, cached) = rx
                    .recv_timeout(Duration::from_secs(15))
                    .map_err(|_| format!("worker={workers} 嵌套 install 超时/死锁"))?;
                handle.join().map_err(|_| "嵌套线程 panic".to_string())?;
                assert_eq!(nested, direct, "worker={workers} 嵌套冷调用");
                assert_eq!(cached, direct, "worker={workers} 嵌套缓存调用");
            }
            Ok(())
        })();
        let _ = crate::parallel::configure_worker_limit(4);
        result.unwrap();
    }

    #[test]
    fn relative_time_latest_anchor_filter_and_cancel_semantics_unchanged() {
        use crate::cancel::CancelToken;
        use crate::plan::compute_plan;
        fn visible(plan: &crate::plan::PlanResult) -> Vec<u64> {
            match &plan.visible {
                Some(bitmap) => bitmap.to_vec(),
                None => (0..plan.universe).collect(),
            }
        }
        let text = concat!(
            "2026-01-01 10:00:00 old\n",
            "2026-01-01 12:00:00 latest\n",
            "2026-01-01 11:30:00 mid\n",
            "no timestamp\n"
        );
        let source =
            SourceFile::from_memory("relative.log", text.as_bytes().to_vec(), Some("utf-8"), 1)
                .unwrap();
        let layers = crate::layers::parse_layers(&serde_json::json!([{
            "id": "rel",
            "type": "RELATIVE_TIME_FILTER",
            "name": "rel",
            "enabled": true,
            "config": {"anchor": "latest", "unit": "hours", "value": 1, "exclude_older": true}
        }]))
        .unwrap();
        let plan = compute_plan(&source, &layers, None, None).unwrap();
        assert_eq!(visible(&plan), vec![1, 2]);

        let keep_all = crate::layers::parse_layers(&serde_json::json!([{
            "id": "rel",
            "type": "RELATIVE_TIME_FILTER",
            "name": "rel",
            "enabled": true,
            "config": {"anchor": "latest", "unit": "hours", "value": 1, "exclude_older": false}
        }]))
        .unwrap();
        let plan_all = compute_plan(&source, &keep_all, None, None).unwrap();
        assert_eq!(visible(&plan_all), vec![0, 1, 2, 3]);

        for config in [
            serde_json::json!({"anchor":"weeks","unit":"hours","value":1}),
            serde_json::json!({"anchor":"latest","unit":"weeks","value":1}),
            serde_json::json!({"anchor":"latest","unit":"hours","value":0}),
            serde_json::json!({"anchor":"latest","unit":"hours","value":-1}),
            serde_json::json!({"anchor":"latest","unit":"days","value":100000000}),
        ] {
            let invalid_layers = crate::layers::parse_layers(&serde_json::json!([{
                "id": "rel",
                "type": "RELATIVE_TIME_FILTER",
                "name": "rel",
                "enabled": true,
                "config": config
            }]))
            .unwrap();
            let invalid_plan = compute_plan(&source, &invalid_layers, None, None).unwrap();
            assert_eq!(visible(&invalid_plan), vec![0, 1, 2, 3]);
        }

        // 取消语义现状：预取消令牌在入口返回 Cancelled，且不会提前触发/填充 latest 缓存
        let fresh =
            SourceFile::from_memory("fresh.log", text.as_bytes().to_vec(), Some("utf-8"), 2)
                .unwrap();
        let token = CancelToken::new();
        token.cancel();
        assert!(matches!(
            compute_plan(&fresh, &layers, None, Some(&token)),
            Err(CoreError::Cancelled)
        ));
        assert!(fresh.latest_timestamp.get().is_none());
        assert_eq!(
            fresh.latest_timestamp().map(|t| t.to_string()).as_deref(),
            Some("2026-01-01 12:00:00")
        );
    }

    fn assert_batch_matches_read_physical(src: &SourceFile, lines: &[u64]) {
        let expected: Vec<Option<String>> = lines
            .iter()
            .map(|&line| src.read_physical(line))
            .collect();
        assert_eq!(
            src.read_physical_lines(lines),
            expected,
            "batch mismatch for lines={lines:?}"
        );
    }

    #[test]
    fn read_physical_lines_preserves_order_duplicates_and_bounds() {
        let src = SourceFile::from_memory(
            "batch-utf8.log",
            "alpha\r\nbeta\n\ngamma\nlast".as_bytes().to_vec(),
            Some("utf-8"),
            1,
        )
        .unwrap();
        assert_eq!(src.line_count(), 5);
        let line_count = src.line_count();
        let cases: Vec<Vec<u64>> = vec![
            vec![],
            vec![0],
            vec![0, 1, 2, 3, 4],
            vec![4, 3, 2, 1, 0],
            vec![3, 0, 4, 1, 2],
            vec![1, 1, 1],
            vec![2, 0, 2, 4, 0, 4],
            vec![0, line_count, line_count - 1, line_count + 1, u64::MAX, 2],
            vec![u64::MAX, line_count, line_count + 7],
        ];
        for lines in cases {
            assert_batch_matches_read_physical(&src, &lines);
        }
        assert_eq!(src.read_physical_lines(&[]), Vec::<Option<String>>::new());
        assert_eq!(
            src.read_physical_lines(&[line_count, line_count + 1, u64::MAX]),
            vec![None, None, None]
        );

        let empty = SourceFile::from_memory("empty.log", Vec::new(), Some("utf-8"), 1).unwrap();
        assert_eq!(empty.line_count(), 0);
        assert_eq!(empty.read_physical_lines(&[]), Vec::<Option<String>>::new());
        assert_eq!(
            empty.read_physical_lines(&[0, 1, u64::MAX]),
            vec![None, None, None]
        );
        assert!(RawLineIter::from_line(&empty.index, empty.data(), 0).is_none());

        let bom_only = SourceFile::from_memory(
            "bom-only.log",
            vec![0xef, 0xbb, 0xbf],
            Some("utf-8"),
            1,
        )
        .unwrap();
        assert_eq!(bom_only.line_count(), 0);
        assert_eq!(bom_only.read_physical_lines(&[0]), vec![None]);
        assert!(RawLineIter::from_line(&bom_only.index, bom_only.data(), 0).is_none());

        let bom16 = SourceFile::from_memory(
            "bom16-only.log",
            vec![0xff, 0xfe],
            Some("utf-16-le"),
            1,
        )
        .unwrap();
        assert_eq!(bom16.line_count(), 0);
        assert_eq!(bom16.read_physical_lines(&[0]), vec![None]);

        let last = src.line_count() - 1;
        let mut iter = RawLineIter::from_line(&src.index, src.data(), last).unwrap();
        let (line, bytes) = iter.next().unwrap();
        assert_eq!(line, last);
        assert_eq!(Some(bytes), src.raw_line(last));
        assert!(iter.next().is_none());
        assert!(RawLineIter::from_line(&src.index, src.data(), src.line_count()).is_none());
    }

    #[test]
    fn read_physical_lines_preserves_encodings_line_breaks_and_long_lines() {
        let mut utf8_bom = vec![0xef, 0xbb, 0xbf];
        utf8_bom.extend_from_slice("alpha\r\nbeta\n\n中文\nlast".as_bytes());
        let cases: Vec<(&str, Vec<u8>)> = vec![
            ("utf-8", utf8_bom),
            (
                "gbk",
                encode_text("中文\r\n日志\n\n错误\r\n末行", "gbk"),
            ),
            (
                "utf-16-le",
                encode_text("alpha\r\n中文\n\nβ\r\nlast", "utf-16-le"),
            ),
            (
                "utf-16-be",
                encode_text("alpha\r\n中文\n\nβ\r\nlast", "utf-16-be"),
            ),
        ];
        for (encoding, bytes) in cases {
            let src = SourceFile::from_memory(
                &format!("batch-{encoding}.log"),
                bytes,
                Some(encoding),
                1,
            )
            .unwrap();
            assert!(src.line_count() > 0, "encoding={encoding}");
            let n = src.line_count();
            let mut lines: Vec<u64> = (0..n).collect();
            lines.reverse();
            lines.extend([0, 0, n - 1, n, n + 3, u64::MAX]);
            assert_batch_matches_read_physical(&src, &lines);
        }

        let mut le_bom = vec![0xff, 0xfe];
        le_bom.extend_from_slice(&encode_text("a\r\n中\nlast", "utf-16-le"));
        let le_src =
            SourceFile::from_memory("le-bom.log", le_bom, Some("utf-16-le"), 1).unwrap();
        assert_eq!(le_src.line_count(), 3);
        assert_batch_matches_read_physical(&le_src, &[2, 1, 0, 0, 3]);

        let mut be_bom = vec![0xfe, 0xff];
        be_bom.extend_from_slice(&encode_text("a\r\n中\nlast", "utf-16-be"));
        let be_src =
            SourceFile::from_memory("be-bom.log", be_bom, Some("utf-16-be"), 1).unwrap();
        assert_eq!(be_src.line_count(), 3);
        assert_batch_matches_read_physical(&be_src, &[2, 1, 0, 0, 3]);

        let long = "x".repeat(1_100_000);
        let text = format!("head\n{long}\n尾部\n");
        let long_src = SourceFile::from_memory(
            "long.log",
            text.into_bytes(),
            Some("utf-8"),
            1,
        )
        .unwrap();
        assert_eq!(long_src.line_count(), 3);
        assert_batch_matches_read_physical(&long_src, &[2, 1, 0, 1, 3]);
        let got = long_src.read_physical_lines(&[1]);
        assert_eq!(got[0].as_deref().map(str::len), Some(1_100_000));
    }

    #[test]
    fn read_physical_lines_jumps_by_checkpoint_and_dedups_decodes() {
        let text = build_multiblock_text("utf8", 60_000, 0, "\n");
        let src = SourceFile::from_memory(
            "batch-multiblock.log",
            text.into_bytes(),
            Some("utf-8"),
            1,
        )
        .unwrap();
        assert!(src.line_count() > 50_000);
        assert!(src.index.checkpoints.len() >= 3);
        let cps = &src.index.checkpoints;
        let block_start = cps[1].line + 10;
        let block_end = cps.get(2).map(|c| c.line).unwrap_or_else(|| src.line_count());
        assert!(block_end > block_start + 900);
        let dense: Vec<u64> = (0..150).map(|i| block_start + i * 6).collect();

        cursor_probe::reset();
        let out = src.read_physical_lines(&dense);
        let expected: Vec<Option<String>> = dense
            .iter()
            .map(|&line| src.read_physical(line))
            .collect();
        assert_eq!(out, expected);
        assert_eq!(cursor_probe::snapshot(), (1, 745, 150));

        let mut reversed = dense.clone();
        reversed.reverse();
        cursor_probe::reset();
        assert_batch_matches_read_physical(&src, &reversed);
        assert_eq!(cursor_probe::snapshot(), (1, 745, 150));

        let mut mixed = dense.clone();
        mixed.extend(dense.iter().step_by(7).copied());
        mixed.rotate_left(33);
        mixed.reverse();
        cursor_probe::reset();
        assert_batch_matches_read_physical(&src, &mixed);
        assert_eq!(cursor_probe::snapshot(), (1, 745, 150));

        let duplicate = vec![dense[73]; 100];
        cursor_probe::reset();
        let dup_out = src.read_physical_lines(&duplicate);
        assert_eq!(dup_out.len(), 100);
        assert!(dup_out.iter().all(|item| item == &dup_out[0]));
        assert_eq!(dup_out[0], src.read_physical(dense[73]));
        assert_eq!(cursor_probe::snapshot(), (1, 0, 1));

        cursor_probe::reset();
        assert_batch_matches_read_physical(&src, &[dense[37]]);
        assert_eq!(cursor_probe::snapshot(), (1, 0, 1));

        let cross: Vec<u64> = cps.iter().take(3).map(|cp| cp.line).collect();
        assert_eq!(cross.len(), 3);
        cursor_probe::reset();
        assert_batch_matches_read_physical(&src, &cross);
        assert_eq!(cursor_probe::snapshot(), (3, 0, 3));

        let boundary = vec![
            cps[1].line.saturating_sub(1),
            cps[1].line,
            cps[1].line + 1,
        ];
        cursor_probe::reset();
        assert_batch_matches_read_physical(&src, &boundary);
        assert_eq!(cursor_probe::snapshot(), (2, 0, 3));

        let last = src.line_count() - 1;
        let edges = vec![
            0,
            cps[1].line - 1,
            cps[1].line,
            last,
            src.line_count(),
            src.line_count() + 1,
            u64::MAX,
        ];
        assert_batch_matches_read_physical(&src, &edges);
    }
}


#[cfg(test)]
mod provider_tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn memory_and_file_providers_share_index_semantics_and_empty_boundaries() {
        let content = b"2026-01-01 INFO alpha\n2026-01-01 ERROR beta\nlast";
        let memory = MemorySourceProvider::new("mem.log", content.to_vec());
        let from_mem = SourceFile::from_provider(&memory, None, 1).unwrap();
        assert_eq!(from_mem.line_count(), 3);
        assert_eq!(from_mem.read_physical(2).as_deref(), Some("last"));
        assert_eq!(from_mem.raw_line(3), None);
        assert_eq!(from_mem.line_byte_range(3), None);

        let mut file = tempfile::NamedTempFile::new().unwrap();
        file.write_all(content).unwrap();
        file.flush().unwrap();
        let from_file = SourceFile::from_provider(&FileSourceProvider::new(file.path()), None, 1).unwrap();
        assert_eq!(from_file.line_count(), from_mem.line_count());
        assert_eq!(from_file.read_physical(1), from_mem.read_physical(1));
        assert_eq!(from_file.line_byte_range(1), from_mem.line_byte_range(1));

        let empty = SourceFile::from_provider(
            &MemorySourceProvider::new("empty.log", Vec::new()),
            None,
            2,
        )
        .unwrap();
        assert_eq!(empty.size, 0);
        assert_eq!(empty.line_count(), 0);
        assert_eq!(empty.raw_lines().count(), 0);
        assert!(empty.chunks().is_empty());
        assert_eq!(empty.read_physical(0), None);

        let missing = FileSourceProvider::new("/definitely/missing/provider.log");
        assert!(SourceFile::from_provider(&missing, None, 3).is_err());
    }

    #[test]
    fn latest_timestamp_cache_survives_incremental_append_and_tracks_touched_last_line() {
        let mut file = tempfile::NamedTempFile::new().unwrap();
        let first_line = b"2026-01-01 10:00:00 alpha\n";
        file.write_all(first_line)
            .unwrap();
        file.write_all(b"2026-01-01 11:00:00 beta\nplain last line")
            .unwrap();
        file.flush().unwrap();
        let old = SourceFile::open(file.path(), file.path(), false, None, 1).unwrap();
        assert_eq!(
            old.latest_timestamp().map(|t| t.to_string()).as_deref(),
            Some("2026-01-01 11:00:00")
        );
        assert_eq!(
            old.latest_timestamp().map(|t| t.to_string()).as_deref(),
            Some("2026-01-01 11:00:00"),
            "重复调用命中缓存且结果一致"
        );
        // cutoff 视图只统计前缀行，不继承完整文件缓存
        let cutoff = old.cutoff_view(first_line.len() as u64, 9);
        assert_eq!(
            cutoff.latest_timestamp().map(|t| t.to_string()).as_deref(),
            Some("2026-01-01 10:00:00")
        );

        // 补全原末行（无换行）并写入更晚时间戳 → touched_last_line + 增量缓存更新
        {
            use std::io::Write;
            let mut handle = std::fs::OpenOptions::new()
                .append(true)
                .open(file.path())
                .unwrap();
            handle.write_all(b" 2026-01-01 12:30:00").unwrap();
            handle.flush().unwrap();
        }
        let (appended, touched) = SourceFile::open_incremental(&old, None, 2).unwrap();
        assert!(touched);
        assert_eq!(
            appended.latest_timestamp().map(|t| t.to_string()).as_deref(),
            Some("2026-01-01 12:30:00")
        );

        // 追加更早时间戳的新行 → 最大时间戳保持
        {
            use std::io::Write;
            let mut handle = std::fs::OpenOptions::new()
                .append(true)
                .open(file.path())
                .unwrap();
            handle
                .write_all(b"\n2026-01-01 08:00:00 older appended\n")
                .unwrap();
            handle.flush().unwrap();
        }
        let (newer, _touched2) = SourceFile::open_incremental(&appended, None, 3).unwrap();
        assert_eq!(
            newer.latest_timestamp().map(|t| t.to_string()).as_deref(),
            Some("2026-01-01 12:30:00")
        );
    }

    #[test]
    fn prefix_fingerprint_matches_shared_guard_and_rejects_short_or_changed() {
        let old = SourceFile::from_memory("a.log", b"alpha\n".to_vec(), None, 1).unwrap();
        let appended =
            SourceFile::from_memory("a.log", b"alpha\nbeta\n".to_vec(), None, 2).unwrap();
        assert!(
            appended.prefix_matches_fingerprint(old.size, old.content_fingerprint()),
            "未改写前缀的追加必须通过共享前缀指纹校验"
        );
        let rewritten =
            SourceFile::from_memory("a.log", b"gamma\nbeta\n".to_vec(), None, 3).unwrap();
        assert!(
            !rewritten.prefix_matches_fingerprint(old.size, old.content_fingerprint()),
            "同长度不同前缀必须被共享前缀指纹校验拒绝"
        );
        assert!(
            !appended.prefix_matches_fingerprint(1024, old.content_fingerprint()),
            "前缀长度超过当前内容长度必须返回 false"
        );
        assert!(appended.prefix_matches_fingerprint(0, &content_fingerprint(&[])));
    }

    #[test]
    fn file_content_fingerprint_matches_shared_sampling_contract() {
        let dir = tempfile::tempdir().unwrap();
        let small = dir.path().join("small.log");
        std::fs::write(&small, b"small content\n").unwrap();
        let small_bytes = std::fs::read(&small).unwrap();
        assert_eq!(
            file_content_fingerprint(&small).unwrap(),
            content_fingerprint(&small_bytes)
        );
        assert_eq!(content_fingerprint(&[]).len(), 64);
        assert_eq!(file_content_fingerprint(&small).unwrap().len(), 64);

        let large = dir.path().join("large.log");
        let mut bytes = vec![b'a'; 700 * 1024];
        for (index, slot) in bytes.iter_mut().enumerate() {
            *slot = (index % 251) as u8;
        }
        std::fs::write(&large, &bytes).unwrap();
        assert_eq!(
            file_content_fingerprint(&large).unwrap(),
            content_fingerprint(&bytes),
            "文件指纹必须与内容指纹使用同一采样窗口"
        );
        bytes[350 * 1024] ^= 0xFF;
        std::fs::write(&large, &bytes).unwrap();
        assert_ne!(
            file_content_fingerprint(&large).unwrap(),
            content_fingerprint(&{
                let mut original = bytes.clone();
                original[350 * 1024] ^= 0xFF;
                original
            })
        );
    }

    // Windows 上已映射文件不能被截断改写（ERROR_USER_MAPPED_FILE），该路径仅 Unix 可复现。
    #[cfg(unix)]
    #[test]
    fn incremental_open_rejects_in_place_rewritten_prefix() {
        let mut file = tempfile::NamedTempFile::new().unwrap();
        let mut original = String::new();
        while original.len() < 80_000 {
            original.push_str("2026-01-01 INFO original line payload\n");
        }
        file.write_all(original.as_bytes()).unwrap();
        file.flush().unwrap();
        let old = SourceFile::open(file.path(), file.path(), false, None, 1).unwrap();

        // 同 inode 截断并原地写入更大且不同的内容（copytruncate）：旧映射内容随之变化，必须用打开时指纹拒绝增量。
        let mut replacement = String::new();
        while replacement.len() < original.len() + 4096 {
            replacement.push_str("REPLACED copytruncate line\n");
        }
        std::fs::write(file.path(), &replacement).unwrap();
        let error = SourceFile::open_incremental(&old, None, 2)
            .err()
            .expect("rewritten prefix must be rejected");
        assert!(matches!(error, CoreError::AppendConflict(_)), "{error:?}");
    }
}

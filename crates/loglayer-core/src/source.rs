//! 本地不可变文件源、稀疏块行目录与有界行读取。

use crate::encoding::{self, EncodingSpec};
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

impl LineIndex {
    pub fn build(data: &[u8], encoding: &str) -> Self {
        let sp = encoding::spec(encoding);
        let size = data.len() as u64;
        let bom_len = encoding::bom_length(data, sp.id);
        if bom_len as u64 >= size {
            return Self {
                checkpoints: Vec::new(),
                line_count: 0,
                bom_len,
                line_break: sp.line_break,
                size,
                next_checkpoint: bom_len as u64 + BLOCK_BYTES,
            };
        }

        let mut checkpoints = vec![Checkpoint { offset: bom_len as u64, line: 0 }];
        let mut next_cp = bom_len as u64 + BLOCK_BYTES;
        let mut line_count: u64 = 0;
        let skip = bom_len;

        if sp.line_break.len() == 1 {
            let needle = sp.line_break[0];
            let mut pos = skip;
            let mut ended_at_eof = false;
            for rel in memchr::memchr_iter(needle, &data[skip..]) {
                let break_pos = skip + rel;
                let next = break_pos + 1;
                line_count += 1;
                if next >= data.len() {
                    pos = next;
                    ended_at_eof = true;
                    break;
                }
                pos = next;
                if next as u64 >= next_cp {
                    checkpoints.push(Checkpoint { offset: next as u64, line: line_count });
                    while next as u64 >= next_cp {
                        next_cp += BLOCK_BYTES;
                    }
                }
            }
            if !ended_at_eof && pos < data.len() {
                line_count += 1;
            }
        } else {
            let mut pos = skip;
            loop {
                let Some(break_pos) = find_break(data, pos, sp.line_break) else {
                    if pos < data.len() {
                        line_count += 1;
                    }
                    break;
                };
                line_count += 1;
                let next = break_pos + sp.line_break.len();
                if next >= data.len() {
                    break;
                }
                pos = next;
                if next as u64 >= next_cp {
                    checkpoints.push(Checkpoint { offset: next as u64, line: line_count });
                    while next as u64 >= next_cp {
                        next_cp += BLOCK_BYTES;
                    }
                }
            }
        }

        Self { checkpoints, line_count, bom_len, line_break: sp.line_break, size, next_checkpoint: next_cp }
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

impl SourceFile {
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
            let mut latest: Option<chrono::NaiveDateTime> = None;
            for (_, bytes) in self.raw_lines() {
                let text = self.decode_cow(bytes);
                if let Some(ts) = crate::time_index::parse_time_for_filter(&text, "auto") {
                    if latest.map(|value| ts > value).unwrap_or(true) {
                        latest = Some(ts);
                    }
                }
            }
            latest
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
            let lines = if start_line == 0 {
                Some(RawLineIter::from_start(&source.index, source.data()))
            } else {
                RawLineIter::from_line(&source.index, source.data(), start_line)
            };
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
    use std::io::Write;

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

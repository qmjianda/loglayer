//! 本地不可变文件源、稀疏块行目录与有界行读取。

use crate::encoding::{self, EncodingSpec};
use memchr::memchr;
use memmap2::{Mmap, MmapOptions};
use std::fs::File;
use std::path::{Path, PathBuf};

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
}

#[derive(Debug, Clone, Copy)]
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
}

fn find_break(data: &[u8], from: usize, lb: &[u8]) -> Option<usize> {
    if from >= data.len() {
        return None;
    }
    if lb.len() == 1 {
        return memchr(lb[0], &data[from..]).map(|p| from + p);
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

        Self { checkpoints, line_count, bom_len, line_break: sp.line_break, size }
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

enum Backing {
    Mmap(Mmap),
    Empty,
}

/// 不可变源版本：mmap + 编码 + 稀疏块行目录。
pub struct SourceFile {
    pub path: PathBuf,
    pub source_path: PathBuf,
    pub compressed: bool,
    pub size: u64,
    pub encoding: String,
    pub encoding_label: String,
    pub encoding_source: String,
    backing: Backing,
    pub index: LineIndex,
    pub generation: u64,
}

impl SourceFile {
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
        Ok(Self {
            path: path.to_path_buf(),
            source_path: source_path.to_path_buf(),
            compressed,
            size,
            encoding: detection.encoding,
            encoding_label: sp.label.to_string(),
            encoding_source: detection.source,
            backing: match mmap {
                Some(m) => Backing::Mmap(m),
                None => Backing::Empty,
            },
            index,
            generation,
        })
    }

    pub fn data(&self) -> &[u8] {
        match &self.backing {
            Backing::Mmap(m) => &m[..],
            Backing::Empty => &[],
        }
    }

    pub fn line_count(&self) -> u64 {
        self.index.line_count
    }

    pub fn sample(&self) -> &[u8] {
        let limit = (self.size as usize).min(65536);
        &self.data()[..limit]
    }

    pub fn reindex_with_encoding(&mut self, requested: Option<&str>) -> Result<(), CoreError> {
        let detection = encoding::resolve_encoding(requested, self.sample())
            .map_err(CoreError::InvalidEncoding)?;
        let sp = encoding::spec(&detection.encoding);
        self.index = LineIndex::build(self.data(), &detection.encoding);
        self.encoding = detection.encoding;
        self.encoding_label = sp.label.to_string();
        self.encoding_source = detection.source;
        Ok(())
    }

    pub fn raw_lines(&self) -> RawLineIter<'_> {
        RawLineIter::from_start(&self.index, self.data())
    }

    pub fn raw_line(&self, line: u64) -> Option<&[u8]> {
        self.index.line_slice(self.data(), line)
    }

    pub fn decode_line(&self, bytes: &[u8]) -> String {
        encoding::decode_bytes(bytes, &self.encoding)
    }

    pub fn decode_cow<'a>(&self, bytes: &'a [u8]) -> std::borrow::Cow<'a, str> {
        encoding::decode_cow(bytes, &self.encoding)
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

//! 行级匹配器与搜索执行：文本/正则/大小写/全词 + 编码感知。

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

/// 在源文件上按行匹配，返回升序物理行号。
pub fn search_lines(
    source: &SourceFile,
    matcher: &LineMatcher,
) -> Result<Vec<u64>, CoreError> {
    if matcher.query.is_empty() && !matcher.invert {
        return Ok(Vec::new());
    }
    let ascii_compatible = source.index.line_break.len() == 1;
    let lb = source.index.line_break;
    let chunks = source.chunks();
    let per_chunk: Vec<Vec<u64>> = chunks
        .par_iter()
        .map(|(line_start, bytes)| {
            let mut local = Vec::new();
            for (idx, line_bytes) in SourceFile::chunk_iter(bytes, *line_start, lb) {
                let matched = if matcher.bytes.is_some() && ascii_compatible {
                    matcher.matches_bytes(line_bytes, true)
                } else {
                    let cow = source.decode_cow(line_bytes);
                    matcher.matches_text(&cow)
                };
                if matched {
                    local.push(idx);
                }
            }
            local
        })
        .collect();
    let mut out = Vec::new();
    for mut chunk in per_chunk {
        out.append(&mut chunk);
    }
    Ok(out)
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
    fn unix_query_unicode() {
        let m = LineMatcher::compile("错误", false, false, false, false).unwrap();
        assert!(m.matches_text("发生错误了"));
        assert!(m.matches_bytes("发生错误了".as_bytes(), true));
    }
}

//! 编码注册表、检测与解码（与既有 Python 行为保持一致的稳定编码 id）。

use encoding_rs::{
    Encoding, BIG5, EUC_JP, EUC_KR, GB18030, GBK, SHIFT_JIS, UTF_16BE, UTF_16LE, UTF_8,
    WINDOWS_1251, WINDOWS_1252,
};

#[derive(Debug, Clone, Copy)]
pub struct EncodingSpec {
    pub id: &'static str,
    pub label: &'static str,
    pub line_break: &'static [u8],
    pub bom: &'static [u8],
}

pub const SUPPORTED_ENCODINGS: &[EncodingSpec] = &[
    EncodingSpec { id: "utf-8", label: "UTF-8", line_break: b"\n", bom: b"\xef\xbb\xbf" },
    EncodingSpec { id: "utf-16-le", label: "UTF-16 LE", line_break: b"\n\0", bom: b"\xff\xfe" },
    EncodingSpec { id: "utf-16-be", label: "UTF-16 BE", line_break: b"\0\n", bom: b"\xfe\xff" },
    EncodingSpec { id: "gbk", label: "GBK", line_break: b"\n", bom: b"" },
    EncodingSpec { id: "gb18030", label: "GB18030", line_break: b"\n", bom: b"" },
    EncodingSpec { id: "big5", label: "Big5", line_break: b"\n", bom: b"" },
    EncodingSpec { id: "shift_jis", label: "Shift_JIS", line_break: b"\n", bom: b"" },
    EncodingSpec { id: "euc-jp", label: "EUC-JP", line_break: b"\n", bom: b"" },
    EncodingSpec { id: "euc-kr", label: "EUC-KR", line_break: b"\n", bom: b"" },
    EncodingSpec { id: "windows-1252", label: "Windows-1252", line_break: b"\n", bom: b"" },
    EncodingSpec { id: "windows-1251", label: "Windows-1251", line_break: b"\n", bom: b"" },
];

fn alias_key(value: &str) -> String {
    value.trim().to_lowercase().replace(['_', '-', ' '], "")
}

pub fn normalize_encoding(name: &str) -> Option<&'static str> {
    let key = alias_key(name);
    let id = match key.as_str() {
        "utf8" | "utf8sig" | "ascii" | "usascii" => "utf-8",
        "utf16le" | "utf16" => "utf-16-le",
        "utf16be" => "utf-16-be",
        "gbk" | "gb2312" | "gb231280" | "cp936" | "xgbk" => "gbk",
        "gb18030" => "gb18030",
        "big5" | "big5hkscs" | "cp950" | "csbig5" => "big5",
        "shiftjis" | "sjis" | "cp932" | "windows31j" | "ms932" | "xsjis" => "shift_jis",
        "eucjp" | "xeucjp" => "euc-jp",
        "euckr" | "cp949" | "windows949" | "ksc5601" | "ksc56011987" => "euc-kr",
        "windows1252" | "cp1252" | "latin1" | "iso88591" => "windows-1252",
        "windows1251" | "cp1251" => "windows-1251",
        _ => return None,
    };
    if SUPPORTED_ENCODINGS.iter().any(|s| s.id == id) {
        Some(id)
    } else {
        None
    }
}

pub fn spec(encoding: &str) -> EncodingSpec {
    let id = normalize_encoding(encoding).unwrap_or("utf-8");
    *SUPPORTED_ENCODINGS.iter().find(|s| s.id == id).unwrap()
}

fn encoding_rs_for(id: &str) -> &'static Encoding {
    match id {
        "utf-8" => UTF_8,
        "utf-16-le" => UTF_16LE,
        "utf-16-be" => UTF_16BE,
        "gbk" => GBK,
        "gb18030" => GB18030,
        "big5" => BIG5,
        "shift_jis" => SHIFT_JIS,
        "euc-jp" => EUC_JP,
        "euc-kr" => EUC_KR,
        "windows-1252" => WINDOWS_1252,
        "windows-1251" => WINDOWS_1251,
        _ => UTF_8,
    }
}

pub fn decode_bytes(data: &[u8], encoding: &str) -> String {
    decode_cow(data, encoding).into_owned()
}

pub fn decode_cow<'a>(data: &'a [u8], encoding: &str) -> std::borrow::Cow<'a, str> {
    let id = normalize_encoding(encoding).unwrap_or("utf-8");
    let mut slice = data;
    let sp = spec(id);
    if !sp.bom.is_empty() && slice.starts_with(sp.bom) {
        slice = &slice[sp.bom.len()..];
    }
    if id == "utf-8" {
        String::from_utf8_lossy(slice)
    } else {
        encoding_rs_for(id).decode_without_bom_handling(slice).0
    }
}

pub fn bom_length(data: &[u8], encoding: &str) -> usize {
    let sp = spec(encoding);
    if !sp.bom.is_empty() && data.starts_with(sp.bom) {
        sp.bom.len()
    } else {
        0
    }
}

#[derive(Debug, Clone)]
pub struct Detection {
    pub encoding: String,
    pub source: String,
}

fn valid_utf8_prefix(sample: &[u8]) -> bool {
    match std::str::from_utf8(sample) {
        Ok(_) => true,
        Err(e) => e.error_len().is_none(),
    }
}

fn detect_utf16_without_bom(sample: &[u8]) -> Option<&'static str> {
    if sample.len() < 4 {
        return None;
    }
    let pairs = sample.len() / 2;
    let threshold = (pairs / 10).max(2);
    let even_nuls = sample.iter().step_by(2).filter(|&&b| b == 0).count();
    let odd_nuls = sample.iter().skip(1).step_by(2).filter(|&&b| b == 0).count();
    if odd_nuls >= threshold && odd_nuls > even_nuls * 8 {
        return Some("utf-16-le");
    }
    if even_nuls >= threshold && even_nuls > odd_nuls * 8 {
        return Some("utf-16-be");
    }
    None
}

fn map_detected_encoding(enc: &'static Encoding) -> Option<&'static str> {
    let name = enc.name().to_lowercase();
    if name.contains("gbk") {
        return Some("gbk");
    }
    if name.contains("gb18030") {
        return Some("gb18030");
    }
    if name.contains("big5") {
        return Some("big5");
    }
    if name.contains("shift_jis") || name.contains("shift-jis") {
        return Some("shift_jis");
    }
    if name.contains("euc-jp") || name.contains("euc_jp") {
        return Some("euc-jp");
    }
    if name.contains("euc-kr") || name.contains("euc_kr") || name.contains("cp949") {
        return Some("euc-kr");
    }
    if name.contains("1251") {
        return Some("windows-1251");
    }
    if name.contains("1252") || name.contains("iso-8859-1") || name.contains("latin") {
        return Some("windows-1252");
    }
    None
}

pub fn detect_encoding(sample: &[u8]) -> Detection {
    if sample.is_empty() {
        return Detection { encoding: "utf-8".into(), source: "fallback".into() };
    }
    if sample.starts_with(b"\xef\xbb\xbf") {
        return Detection { encoding: "utf-8".into(), source: "bom".into() };
    }
    if sample.starts_with(b"\xff\xfe") {
        return Detection { encoding: "utf-16-le".into(), source: "bom".into() };
    }
    if sample.starts_with(b"\xfe\xff") {
        return Detection { encoding: "utf-16-be".into(), source: "bom".into() };
    }
    if let Some(enc) = detect_utf16_without_bom(sample) {
        return Detection { encoding: enc.into(), source: "utf-16".into() };
    }
    if valid_utf8_prefix(sample) {
        return Detection { encoding: "utf-8".into(), source: "utf-8".into() };
    }
    let mut detector = chardetng::EncodingDetector::new();
    detector.feed(sample, true);
    let guessed = detector.guess(None, true);
    if let Some(id) = map_detected_encoding(guessed) {
        if id == "gbk" && std::str::from_utf8(sample).is_err() {
            // chardetng 对 GBK 变体可能返回 gbk；保留 gbk，若解码含错误可回退 gb18030。
            let (_, _, had_errors) = encoding_rs_for(id).decode(sample);
            if had_errors {
                return Detection { encoding: "gb18030".into(), source: "detected".into() };
            }
        }
        return Detection { encoding: id.into(), source: "detected".into() };
    }
    Detection { encoding: "utf-8".into(), source: "fallback".into() }
}

pub fn resolve_encoding(requested: Option<&str>, sample: &[u8]) -> Result<Detection, String> {
    match requested {
        None | Some("") | Some("auto") => Ok(detect_encoding(sample)),
        Some(value) => match normalize_encoding(value) {
            Some(id) => Ok(Detection { encoding: id.into(), source: "user".into() }),
            None => Err(format!("Unsupported encoding: {value:?}")),
        },
    }
}

pub fn list_encoding_options() -> Vec<serde_json::Value> {
    SUPPORTED_ENCODINGS
        .iter()
        .map(|s| serde_json::json!({ "id": s.id, "label": s.label }))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bom_and_utf16_detection() {
        assert_eq!(detect_encoding(b"\xef\xbb\xbfhello").encoding, "utf-8");
        assert_eq!(detect_encoding(b"\xff\xfea\0b\0").encoding, "utf-16-le");
        assert_eq!(detect_encoding(b"\xfe\xff\0a\0b").encoding, "utf-16-be");
        assert_eq!(detect_encoding(b"a\0b\0c\0").encoding, "utf-16-le");
    }

    #[test]
    fn gbk_detection_and_decode() {
        let sample = "错误 警告 日志 测试 中文 内容".as_bytes();
        let (encoded, _, _) = GBK.encode("错误 警告 日志 测试 中文 内容");
        let det = detect_encoding(&encoded);
        assert!(matches!(det.encoding.as_str(), "gbk" | "gb18030"));
        assert_eq!(decode_bytes(&encoded, "gbk"), "错误 警告 日志 测试 中文 内容");
        let _ = sample;
    }
}

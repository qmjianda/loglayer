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

/// 规范化后的别名表（按 key 字典序排序，供二分查找；覆盖全部旧别名与 canonical id）。
/// 键互不重叠，值均为 `SUPPORTED_ENCODINGS` 中的 canonical id。
const ALIAS_TABLE: &[(&str, &str)] = &[
    ("ascii", "utf-8"),
    ("big5", "big5"),
    ("big5hkscs", "big5"),
    ("cp1251", "windows-1251"),
    ("cp1252", "windows-1252"),
    ("cp932", "shift_jis"),
    ("cp936", "gbk"),
    ("cp949", "euc-kr"),
    ("cp950", "big5"),
    ("csbig5", "big5"),
    ("eucjp", "euc-jp"),
    ("euckr", "euc-kr"),
    ("gb18030", "gb18030"),
    ("gb2312", "gbk"),
    ("gb231280", "gbk"),
    ("gbk", "gbk"),
    ("iso88591", "windows-1252"),
    ("ksc5601", "euc-kr"),
    ("ksc56011987", "euc-kr"),
    ("latin1", "windows-1252"),
    ("ms932", "shift_jis"),
    ("shiftjis", "shift_jis"),
    ("sjis", "shift_jis"),
    ("usascii", "utf-8"),
    ("utf16", "utf-16-le"),
    ("utf16be", "utf-16-be"),
    ("utf16le", "utf-16-le"),
    ("utf8", "utf-8"),
    ("utf8sig", "utf-8"),
    ("windows1251", "windows-1251"),
    ("windows1252", "windows-1252"),
    ("windows31j", "shift_jis"),
    ("windows949", "euc-kr"),
    ("xeucjp", "euc-jp"),
    ("xgbk", "gbk"),
    ("xsjis", "shift_jis"),
];

/// 最长规范化别名为 11 字节（`windows1252`/`windows1251`/`ksc56011987`）；
/// 缓冲只累计“保留字节”（跳过的分隔符不占缓冲），超过上限即不可能是任何别名。
const MAX_ALIAS_KEY_BYTES: usize = 16;

fn lookup_alias_key(key: &[u8]) -> Option<&'static str> {
    ALIAS_TABLE
        .binary_search_by(|(alias, _)| alias.as_bytes().cmp(key))
        .ok()
        .map(|index| ALIAS_TABLE[index].1)
}

/// 旧实现的完整 Unicode 归一化（仅非 ASCII 输入回退路径与测试参考使用）。
fn alias_key(value: &str) -> String {
    value.trim().to_lowercase().replace(['_', '-', ' '], "")
}

fn legacy_normalize_from_key(key: &str) -> Option<&'static str> {
    let id = match key {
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

pub fn normalize_encoding(name: &str) -> Option<&'static str> {
    // canonical id 直接命中（最常见路径），连 trim/缓冲都不需要。
    if let Some(kind) = EncodingKind::from_canonical(name) {
        return Some(kind.canonical_id());
    }
    let trimmed = name.trim();
    if trimmed.is_ascii() {
        // ASCII 快路径：复刻旧 alias_key 的 trim + lowercase + 删除 `_`/`-`/空格，
        // 不构造临时 String。跳过的分隔符不占缓冲，因此 “u + 很多空格 + t_f-8” 仍能匹配。
        let mut buf = [0u8; MAX_ALIAS_KEY_BYTES];
        let mut len = 0usize;
        for &byte in trimmed.as_bytes() {
            let lower = match byte {
                b'_' | b'-' | b' ' => continue,
                b'A'..=b'Z' => byte + (b'a' - b'A'),
                other => other,
            };
            if len == MAX_ALIAS_KEY_BYTES {
                return None;
            }
            buf[len] = lower;
            len += 1;
        }
        lookup_alias_key(&buf[..len])
    } else {
        // 非 ASCII：保留旧路径完整 Unicode to_lowercase/trim 语义。
        legacy_normalize_from_key(&alias_key(name))
    }
}

pub fn spec(encoding: &str) -> EncodingSpec {
    let id = normalize_encoding(encoding).unwrap_or("utf-8");
    *SUPPORTED_ENCODINGS.iter().find(|s| s.id == id).unwrap()
}

/// 11 种受支持编码的内部枚举分派（单一映射事实源，供 trim/decode/encoding_rs_for 共用）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EncodingKind {
    Utf8,
    Utf16Le,
    Utf16Be,
    Gbk,
    Gb18030,
    Big5,
    ShiftJis,
    EucJp,
    EucKr,
    Windows1252,
    Windows1251,
}

impl EncodingKind {
    fn from_canonical(id: &str) -> Option<Self> {
        Some(match id {
            "utf-8" => Self::Utf8,
            "utf-16-le" => Self::Utf16Le,
            "utf-16-be" => Self::Utf16Be,
            "gbk" => Self::Gbk,
            "gb18030" => Self::Gb18030,
            "big5" => Self::Big5,
            "shift_jis" => Self::ShiftJis,
            "euc-jp" => Self::EucJp,
            "euc-kr" => Self::EucKr,
            "windows-1252" => Self::Windows1252,
            "windows-1251" => Self::Windows1251,
            _ => return None,
        })
    }

    fn resolve(encoding: &str) -> Self {
        // canonical id 直接命中，不经过 normalize_encoding / 分配。
        if let Some(kind) = Self::from_canonical(encoding) {
            return kind;
        }
        let id = normalize_encoding(encoding).unwrap_or("utf-8");
        Self::from_canonical(id).unwrap_or(Self::Utf8)
    }

    fn canonical_id(self) -> &'static str {
        match self {
            Self::Utf8 => "utf-8",
            Self::Utf16Le => "utf-16-le",
            Self::Utf16Be => "utf-16-be",
            Self::Gbk => "gbk",
            Self::Gb18030 => "gb18030",
            Self::Big5 => "big5",
            Self::ShiftJis => "shift_jis",
            Self::EucJp => "euc-jp",
            Self::EucKr => "euc-kr",
            Self::Windows1252 => "windows-1252",
            Self::Windows1251 => "windows-1251",
        }
    }

    fn encoding_rs(self) -> &'static Encoding {
        match self {
            Self::Utf8 => UTF_8,
            Self::Utf16Le => UTF_16LE,
            Self::Utf16Be => UTF_16BE,
            Self::Gbk => GBK,
            Self::Gb18030 => GB18030,
            Self::Big5 => BIG5,
            Self::ShiftJis => SHIFT_JIS,
            Self::EucJp => EUC_JP,
            Self::EucKr => EUC_KR,
            Self::Windows1252 => WINDOWS_1252,
            Self::Windows1251 => WINDOWS_1251,
        }
    }

    fn trim_line_cr<'a>(self, bytes: &'a [u8]) -> &'a [u8] {
        match self {
            Self::Utf16Le => trim_utf16_cr(bytes, b"\r\0"),
            Self::Utf16Be => trim_utf16_cr(bytes, b"\0\r"),
            _ => trim_single_byte_cr(bytes),
        }
    }

    fn decode<'a>(self, data: &'a [u8]) -> std::borrow::Cow<'a, str> {
        match self {
            Self::Utf8 => String::from_utf8_lossy(data),
            _ => self.encoding_rs().decode_without_bom_handling(data).0,
        }
    }
}

fn trim_utf16_cr<'a>(bytes: &'a [u8], suffix: &[u8; 2]) -> &'a [u8] {
    if bytes.ends_with(suffix) {
        &bytes[..bytes.len() - 2]
    } else {
        bytes
    }
}

fn trim_single_byte_cr<'a>(bytes: &'a [u8]) -> &'a [u8] {
    if bytes.last() == Some(&b'\r') {
        &bytes[..bytes.len() - 1]
    } else {
        bytes
    }
}

pub fn encoding_rs_for(id: &str) -> &'static Encoding {
    match EncodingKind::from_canonical(id) {
        Some(kind) => kind.encoding_rs(),
        None => UTF_8,
    }
}

/// 去掉 CRLF 物理行在按 `\n`（或 UTF-16 码元换行 `\n\0` / `\0\n`）切分后残留的行尾 CR。
/// 所有行匹配/行摘要/工作区搜索内容应与显示、导出保持同一行内容语义。
pub fn trim_line_cr<'a>(bytes: &'a [u8], encoding: &str) -> &'a [u8] {
    EncodingKind::resolve(encoding).trim_line_cr(bytes)
}

/// 解码片段字节（不剥离 BOM）：与旧 Python `bytes.decode(codec)` 语义一致。
/// 文件级 BOM 由 `LineIndex`/`SourceFile` 在建索引时只在文件起点跳过，逐行解码与
/// 搜索匹配不得再次剥离，否则行首合法 U+FEFF 字符会被静默吞掉。
pub fn decode_bytes(data: &[u8], encoding: &str) -> String {
    decode_cow(data, encoding).into_owned()
}

pub fn decode_cow<'a>(data: &'a [u8], encoding: &str) -> std::borrow::Cow<'a, str> {
    EncodingKind::resolve(encoding).decode(data)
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


fn strict_sample_decode(sample: &[u8], encoding: &'static Encoding) -> Option<String> {
    let mut decoder = encoding.new_decoder_without_bom_handling();
    let mut output = String::with_capacity(sample.len() * 3 + 32);
    let (_, _, replaced) = decoder.decode_to_string(sample, &mut output, false);
    if replaced {
        return None;
    }
    Some(output)
}

fn is_han(code: u32) -> bool {
    (0x4e00..=0x9fff).contains(&code)
        || (0x3400..=0x4dbf).contains(&code)
        || (0xf900..=0xfaff).contains(&code)
        || (0x20000..=0x2ebef).contains(&code)
}

fn is_cjk_punctuation(code: u32) -> bool {
    // 仅全角/CJK 标点算常用字符；半角片假名/半角标点（FF61-FFDC）不计入，避免把整段高字节误当合法日文。
    (0x3000..=0x303f).contains(&code) || (0xff00..=0xff60).contains(&code)
}

fn is_kana(code: u32) -> bool {
    (0x3040..=0x30ff).contains(&code)
}

fn is_small_kana(code: u32) -> bool {
    matches!(
        code,
        0x3041
            | 0x3043
            | 0x3045
            | 0x3047
            | 0x3049
            | 0x3063
            | 0x3065
            | 0x3067
            | 0x3069
            | 0x3083
            | 0x3085
            | 0x3087
            | 0x308e
            | 0x3095
            | 0x3096
            | 0x30a1
            | 0x30a3
            | 0x30a5
            | 0x30a7
            | 0x30a9
            | 0x30c3
            | 0x30e3
            | 0x30e5
            | 0x30e7
            | 0x30ee
            | 0x30f5
            | 0x30f6
    )
}

fn is_kana_vowel(code: u32) -> bool {
    matches!(
        code,
        0x3042 | 0x3044 | 0x3046 | 0x3048 | 0x304a | 0x30a2 | 0x30a4 | 0x30a6 | 0x30a8 | 0x30aa
    )
}

/// 常见韩文音节：用于在短样本候选评分中排除把中文 GBK 字节误解码成随机谚文音节的情况。
const COMMON_HANGUL: &str = concat!(
    "가나다라마바사아자차카타파하고구그기도두드디로루르리모무므미보부브비소수스시오우으이",
    "조주즈지초추츠치코쿠크키토투트티포푸프피호후흐히",
    "오류로그정보사용자인실패성공시스템서버요청응답문서파일설정시간날짜줄번호",
    "메시지디버그경고추적연결클라이언트에러중지시작종료완료진행처리결과값데이터",
    "타입코드함수모듈상태변경감지실행명령입력출력접속해제재시도대기열기본현재",
    "새로운이전다음마지막최대최소전체부분포함제외검색필터정렬목록항목인덱스행",
    "라인스레드프로세스메모리디스크네트워크보안권한사용자이름암호토큰세션종료",
);
fn is_hangul(code: u32) -> bool {
    // 仅预组合谚文音节（韩文日志主体）；兼容字母/半角字母不计入，降低误判。
    (0xac00..=0xd7af).contains(&code)
}

fn is_common_hangul(ch: char) -> bool {
    is_hangul(ch as u32) && COMMON_HANGUL.contains(ch)
}

fn has_gb18030_four_byte_sequence(sample: &[u8]) -> bool {
    let mut i = 0usize;
    while i < sample.len() {
        let first = sample[i];
        if first < 0x80 {
            i += 1;
            continue;
        }
        if (0x81..=0xfe).contains(&first)
            && i + 3 < sample.len()
            && (0x30..=0x39).contains(&sample[i + 1])
            && (0x81..=0xfe).contains(&sample[i + 2])
            && (0x30..=0x39).contains(&sample[i + 3])
        {
            return true;
        }
        i += 2;
    }
    false
}

fn adjust_gb18030(id: &'static str, sample: &[u8]) -> &'static str {
    if id == "gbk" && has_gb18030_four_byte_sequence(sample) {
        "gb18030"
    } else {
        id
    }
}

fn cjk_sample_score(sample: &[u8]) -> Option<&'static str> {
    const CANDIDATES: &[(&str, &Encoding)] = &[
        ("gbk", GBK),
        ("gb18030", GB18030),
        ("big5", BIG5),
        ("shift_jis", SHIFT_JIS),
        ("euc-jp", EUC_JP),
        ("euc-kr", EUC_KR),
    ];
    // 评分：(可信字符数, 日文假名/韩文谚文等特征脚本占比达标, ASCII 外字符数越少越好, 候选优先级)
    let mut best: Option<((usize, usize, std::cmp::Reverse<usize>, std::cmp::Reverse<usize>), &'static str)> = None;
    for (index, (id, encoding)) in CANDIDATES.iter().enumerate() {
        let Some(text) = strict_sample_decode(sample, encoding) else {
            continue;
        };
        let mut non_ascii = 0usize;
        let mut expected = 0usize;
        let mut specific = 0usize;
        let japanese = matches!(*id, "shift_jis" | "euc-jp");
        let korean = *id == "euc-kr";
        let mut prev_kana: Option<u32> = None;
        for ch in text.chars() {
            let code = ch as u32;
            if code < 0x80 {
                prev_kana = None;
                continue;
            }
            non_ascii += 1;
            let han_like = is_han(code) || is_cjk_punctuation(code);
            if japanese && is_kana(code) {
                // 小假名需跟随非元音假名（拒绝「いゅ」这类错位假名带来的伪日文）
                let kana_valid = !is_small_kana(code)
                    || prev_kana
                        .map(|prev| !is_small_kana(prev) && !is_kana_vowel(prev))
                        .unwrap_or(false);
                if kana_valid {
                    expected += 1;
                    if !is_cjk_punctuation(code) {
                        specific += 1;
                    }
                }
                prev_kana = Some(code);
                continue;
            }
            prev_kana = None;
            if korean && is_common_hangul(ch) {
                expected += 1;
                specific += 1;
            } else if han_like {
                expected += 1;
            }
        }
        if non_ascii < 2 || expected * 5 < non_ascii * 4 {
            continue;
        }
        // 日文/韩文文本需有显著比例的特征脚本（>=50%），避免把误判出的少量假名/谚文当作目标语言；
        // 真实日/韩日志（如「エラー」「오류」）通常远高于该阈值。
        let specific_marked = usize::from(specific > 0 && specific * 2 >= expected);
        let score = (
            expected,
            specific_marked,
            std::cmp::Reverse(non_ascii),
            std::cmp::Reverse(index),
        );
        if best.as_ref().map(|(current, _)| score > *current).unwrap_or(true) {
            best = Some((score, id));
        }
    }
    best.map(|(_, id)| id)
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
    let (guessed, assessed) = detector.guess_assess(None, true);
    if let Some(id) = map_detected_encoding(guessed) {
        if matches!(id, "euc-jp" | "shift_jis" | "big5" | "euc-kr") && !assessed {
            if let Some(cjk) = cjk_sample_score(sample) {
                return Detection {
                    encoding: adjust_gb18030(cjk, sample).into(),
                    source: "detected".into(),
                };
            }
        }
        if matches!(id, "euc-jp" | "shift_jis") {
            if let Some(cjk) = cjk_sample_score(sample) {
                if cjk != id {
                    return Detection {
                        encoding: adjust_gb18030(cjk, sample).into(),
                        source: "detected".into(),
                    };
                }
            }
        }
        if id == "gbk" && std::str::from_utf8(sample).is_err() {
            // chardetng 对 GBK 变体可能返回 gbk；保留 gbk，若解码含错误或含 GB18030 四字节序列则回退 gb18030。
            let (_, _, had_errors) = encoding_rs_for(id).decode(sample);
            if had_errors || has_gb18030_four_byte_sequence(sample) {
                return Detection { encoding: "gb18030".into(), source: "detected".into() };
            }
        }
        if id == "windows-1252" || id == "windows-1251" {
            // chardetng 对短样本常误判为单字节西文编码：优先尝试 CJK 候选，
            // 若解码结果包含 C1 控制字符或替换符，则保留 UTF-8 交给严格校验流程。
            if let Some(cjk) = cjk_sample_score(sample) {
                return Detection {
                    encoding: adjust_gb18030(cjk, sample).into(),
                    source: "detected".into(),
                };
            }
            let (text, _, had_errors) = encoding_rs_for(id).decode(sample);
            if had_errors
                || text
                    .chars()
                    .any(|ch| ('\u{80}'..='\u{9f}').contains(&ch))
            {
                return Detection { encoding: "utf-8".into(), source: "fallback".into() };
            }
        }
        return Detection {
            encoding: adjust_gb18030(id, sample).into(),
            source: "detected".into(),
        };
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
    use crate::SourceFile;
    use encoding_rs::{
        Encoding, BIG5, EUC_JP, EUC_KR, GB18030, GBK, SHIFT_JIS, UTF_16BE, UTF_16LE, UTF_8,
        WINDOWS_1251, WINDOWS_1252,
    };
    use std::borrow::Cow;

    fn legacy_alias_key(value: &str) -> String {
        value.trim().to_lowercase().replace(['_', '-', ' '], "")
    }

    fn legacy_normalize_encoding(name: &str) -> Option<&'static str> {
        let key = legacy_alias_key(name);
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

    fn legacy_trim_line_cr<'a>(bytes: &'a [u8], encoding: &str) -> &'a [u8] {
        let id = legacy_normalize_encoding(encoding).unwrap_or("utf-8");
        if id == "utf-16-le" {
            return if bytes.ends_with(b"\r\0") {
                &bytes[..bytes.len() - 2]
            } else {
                bytes
            };
        }
        if id == "utf-16-be" {
            return if bytes.ends_with(b"\0\r") {
                &bytes[..bytes.len() - 2]
            } else {
                bytes
            };
        }
        if bytes.last() == Some(&b'\r') {
            &bytes[..bytes.len() - 1]
        } else {
            bytes
        }
    }

    fn legacy_decode_cow<'a>(data: &'a [u8], encoding: &str) -> Cow<'a, str> {
        let id = legacy_normalize_encoding(encoding).unwrap_or("utf-8");
        if id == "utf-8" {
            String::from_utf8_lossy(data)
        } else {
            encoding_rs_for(id).decode_without_bom_handling(data).0
        }
    }

    const OLD_ALIAS_KEYS: &[&str] = &[
        "utf8", "utf8sig", "ascii", "usascii", "utf16le", "utf16", "utf16be", "gbk", "gb2312",
        "gb231280", "cp936", "xgbk", "gb18030", "big5", "big5hkscs", "cp950", "csbig5",
        "shiftjis", "sjis", "cp932", "windows31j", "ms932", "xsjis", "eucjp", "xeucjp", "euckr",
        "cp949", "windows949", "ksc5601", "ksc56011987", "windows1252", "cp1252", "latin1",
        "iso88591", "windows1251", "cp1251",
    ];

    #[test]
    fn alias_table_is_sorted_unique_and_matches_supported_encodings() {
        assert_eq!(ALIAS_TABLE.len(), 36);
        assert_eq!(OLD_ALIAS_KEYS.len(), ALIAS_TABLE.len());
        for pair in ALIAS_TABLE.windows(2) {
            assert!(pair[0].0 < pair[1].0, "alias table must be sorted & unique");
        }
        for &(key, id) in ALIAS_TABLE {
            assert!(
                SUPPORTED_ENCODINGS.iter().any(|s| s.id == id),
                "alias {key:?} maps to unsupported {id:?}"
            );
            assert_eq!(lookup_alias_key(key.as_bytes()), Some(id));
            assert_eq!(legacy_normalize_encoding(key), Some(id));
            assert!(OLD_ALIAS_KEYS.contains(&key), "missing old alias key {key:?}");
        }
        for &key in OLD_ALIAS_KEYS {
            assert!(
                ALIAS_TABLE.iter().any(|(k, _)| *k == key),
                "table missing old alias key {key:?}"
            );
        }
        for spec in SUPPORTED_ENCODINGS {
            assert_eq!(normalize_encoding(spec.id), Some(spec.id));
            assert_eq!(normalize_encoding(&legacy_alias_key(spec.id)), Some(spec.id));
        }
    }

    #[test]
    fn normalize_encoding_matches_legacy_for_all_aliases_and_variants() {
        let mut inputs: Vec<String> = Vec::new();
        for &(key, _) in ALIAS_TABLE {
            inputs.push(key.to_string());
            inputs.push(key.to_uppercase());
            let mut titled = String::new();
            for (i, c) in key.chars().enumerate() {
                if i % 2 == 0 {
                    titled.extend(c.to_uppercase());
                } else {
                    titled.push(c);
                }
            }
            inputs.push(titled);
            inputs.push(format!(" \t{}\r\n", key));
            inputs.push(format!("\u{a0}{}\u{a0}", key));
            inputs.push(format!("\u{3000}{} ", key.to_uppercase()));
            inputs.push(format!("_{}_-_{}", key, key));
            let mut sep = String::new();
            for (i, c) in key.chars().enumerate() {
                if i > 0 {
                    sep.push(['_', '-', ' '][i % 3]);
                }
                sep.push(c);
            }
            inputs.push(sep);
        }
        for spec in SUPPORTED_ENCODINGS {
            inputs.push(spec.id.to_string());
            inputs.push(spec.id.to_uppercase());
            inputs.push(format!("  {}  ", spec.id));
        }
        for input in inputs {
            assert_eq!(
                normalize_encoding(&input),
                legacy_normalize_encoding(&input),
                "input={input:?}"
            );
        }
    }

    #[test]
    fn normalize_encoding_edge_inputs_match_legacy() {
        let long_unknown_1k = "x".repeat(1000);
        let long_unknown_10k = "x".repeat(10_000);
        let long_repeated = "utf8".repeat(1000);
        let spaced = format!("u{}t_f-8", " ".repeat(1000));
        let underscored = format!("u{}tf-8", "_".repeat(1000));
        let cases: Vec<(String, Option<&'static str>)> = vec![
            (String::new(), None),
            (" ".into(), None),
            ("  \t\n".into(), None),
            ("\t\n\x0b\x0c\r ".into(), None),
            ("utf-7".into(), None),
            ("utf-32".into(), None),
            ("unknown".into(), None),
            ("utf\t8".into(), None),
            ("utf 8".into(), Some("utf-8")),
            ("utf--8".into(), Some("utf-8")),
            ("u t f - 8".into(), Some("utf-8")),
            ("u___t--f  8".into(), Some("utf-8")),
            (spaced, Some("utf-8")),
            (underscored, Some("utf-8")),
            (long_unknown_1k, None),
            (long_unknown_10k, None),
            (long_repeated, None),
            ("\u{a0}utf-8".into(), Some("utf-8")),
            ("utf-8\u{a0}".into(), Some("utf-8")),
            ("\u{3000}UTF_8 ".into(), Some("utf-8")),
            ("utf\u{a0}8".into(), None),
            ("üTf-8".into(), None),
            ("İ".into(), None),
            ("UTF-8\u{0301}".into(), None),
        ];
        for (input, expected) in cases {
            assert_eq!(normalize_encoding(&input), expected, "input={input:?}");
            assert_eq!(
                normalize_encoding(&input),
                legacy_normalize_encoding(&input),
                "legacy mismatch input={input:?}"
            );
        }
    }

    #[test]
    fn trim_line_cr_matches_legacy_across_encodings_and_edges() {
        let long_cr = vec![b'a'; 1024 * 1024 + 3]
            .into_iter()
            .chain(std::iter::once(b'\r'))
            .collect::<Vec<u8>>();
        let cases: Vec<&[u8]> = vec![
            b"",
            b"line",
            b"line\r",
            b"\r",
            b"line\r\r",
            b"a\rb",
            b"A\0\r\0",
            b"\r\0",
            b"\r\0A\0",
            b"A\0\r",
            b"A\0\r\0\r\0",
            b"\0A\0\r",
            b"\0\r",
            b"\0\r\0A",
            b"\0A\r",
            b"\0\r\0\r",
            b"\0x",
            b"\r\0\r\0",
            &[0xc4, 0xe3, 0xba, 0xc3, b'\r'],
            &long_cr,
        ];
        let mut inputs: Vec<String> = SUPPORTED_ENCODINGS
            .iter()
            .map(|s| s.id.to_string())
            .collect();
        inputs.extend(ALIAS_TABLE.iter().map(|(k, _)| k.to_string()));
        inputs.push(String::new());
        inputs.push("unknown".into());
        inputs.push("UTF-16 LE".into());
        for encoding in &inputs {
            for bytes in &cases {
                assert_eq!(
                    trim_line_cr(bytes, encoding),
                    legacy_trim_line_cr(bytes, encoding),
                    "encoding={encoding:?} bytes_len={}",
                    bytes.len()
                );
            }
        }
        assert_eq!(trim_line_cr(b"line\r", "utf-8"), b"line");
        assert_eq!(trim_line_cr(b"line\r", "gbk"), b"line");
        assert_eq!(trim_line_cr(b"\r", "latin1"), b"");
        assert_eq!(trim_line_cr(b"A\0\r\0", "utf-16-le"), b"A\0");
        assert_eq!(trim_line_cr(b"\r\0", "utf-16-le"), b"");
        assert_eq!(trim_line_cr(b"A\0\r", "utf-16-le"), b"A\0\r");
        assert_eq!(trim_line_cr(b"\0A\0\r", "utf-16-be"), b"\0A");
        assert_eq!(trim_line_cr(b"\0\r", "utf-16-be"), b"");
        assert_eq!(trim_line_cr(b"\0A\r", "utf-16-be"), b"\0A\r");
        assert_eq!(trim_line_cr(b"line\r", ""), b"line");
        assert_eq!(trim_line_cr(b"line\r", "unknown"), b"line");
    }

    fn sample_bytes(canonical: &str) -> Vec<Vec<u8>> {
        let enc = encoding_rs_for(canonical);
        let encoded = enc.encode("2026-12-31 12:00:00 INFO 中文 test").0.into_owned();
        let with_crlf = enc.encode("alpha\r\nbeta").0.into_owned();
        let mut cases = vec![
            Vec::new(),
            b"plain ascii".to_vec(),
            encoded,
            with_crlf,
            b"\xef\xbb\xbfBOM line".to_vec(),
            vec![0xff, 0xfe, 0xfd, 0x00],
            b"alpha\r".to_vec(),
            b"alpha\r\r".to_vec(),
        ];
        if canonical == "utf-16-le" || canonical == "utf-16-be" {
            cases.push(vec![0x41, 0x00, 0x0d]);
            cases.push(vec![0x00, 0xd8, 0x41, 0x00]);
            let mut odd = enc.encode("odd tail").0.into_owned();
            odd.push(0x00);
            cases.push(odd);
        }
        if canonical == "utf-8" {
            cases.push(b"bad \xff end".to_vec());
            cases.push(b"valid borrowed".to_vec());
        }
        cases
    }

    #[test]
    fn decode_functions_match_legacy_for_all_encodings() {
        let mut alias_inputs: Vec<(String, &'static str)> = SUPPORTED_ENCODINGS
            .iter()
            .map(|s| (s.id.to_string(), s.id))
            .collect();
        for &(key, id) in ALIAS_TABLE {
            alias_inputs.push((key.to_string(), id));
            alias_inputs.push((key.to_uppercase(), id));
        }
        for (encoding, canonical) in &alias_inputs {
            for bytes in sample_bytes(canonical) {
                let expected_trim = legacy_trim_line_cr(&bytes, canonical);
                assert_eq!(
                    trim_line_cr(&bytes, encoding),
                    expected_trim,
                    "trim encoding={encoding:?} canonical={canonical}"
                );
                let expected_cow = legacy_decode_cow(&bytes, canonical);
                let actual_cow = decode_cow(&bytes, encoding);
                assert_eq!(actual_cow, expected_cow, "cow encoding={encoding:?}");
                assert_eq!(decode_bytes(&bytes, encoding), expected_cow);
                assert_eq!(
                    decode_bytes(&bytes, encoding),
                    legacy_decode_cow(&bytes, canonical).into_owned()
                );
            }
        }
    }

    #[test]
    fn decode_preserves_borrowed_and_invalid_semantics() {
        let borrowed = decode_cow(b"valid borrowed", "utf-8");
        assert!(matches!(borrowed, Cow::Borrowed(_)));
        assert_eq!(borrowed, "valid borrowed");
        let owned = decode_cow(b"bad \xff end", "utf-8");
        assert!(matches!(owned, Cow::Owned(_)));
        assert_eq!(owned, "bad \u{fffd} end");
        assert!(matches!(
            decode_cow(b"valid borrowed", "UTF-8"),
            Cow::Borrowed(_)
        ));
    }

    #[test]
    fn encoding_rs_mapping_spec_and_bom_do_not_drift() {
        let expected: &[(&str, &'static Encoding)] = &[
            ("utf-8", UTF_8),
            ("utf-16-le", UTF_16LE),
            ("utf-16-be", UTF_16BE),
            ("gbk", GBK),
            ("gb18030", GB18030),
            ("big5", BIG5),
            ("shift_jis", SHIFT_JIS),
            ("euc-jp", EUC_JP),
            ("euc-kr", EUC_KR),
            ("windows-1252", WINDOWS_1252),
            ("windows-1251", WINDOWS_1251),
        ];
        assert_eq!(expected.len(), SUPPORTED_ENCODINGS.len());
        for item in SUPPORTED_ENCODINGS {
            let (_, enc) = expected.iter().find(|(id, _)| *id == item.id).unwrap();
            assert!(std::ptr::eq(encoding_rs_for(item.id), *enc), "id={}", item.id);
            assert_eq!(spec(item.id).id, item.id);
            assert_eq!(spec(&legacy_alias_key(item.id)).id, item.id);
            assert_eq!(bom_length(item.bom, item.id), item.bom.len());
            assert_eq!(bom_length(item.bom, &legacy_alias_key(item.id)), item.bom.len());
            for &(alias, canonical) in ALIAS_TABLE {
                if canonical == item.id {
                    let normalized = normalize_encoding(alias).unwrap();
                    assert!(std::ptr::eq(encoding_rs_for(normalized), *enc), "alias={alias}");
                    assert_eq!(spec(alias).id, item.id);
                }
            }
        }
        // `encoding_rs_for` 仅接受 canonical id，别名/未知字符串保持旧行为回退 UTF-8。
        assert!(std::ptr::eq(encoding_rs_for("unknown"), UTF_8));
        assert!(std::ptr::eq(encoding_rs_for("cp950"), UTF_8));
        assert!(std::ptr::eq(encoding_rs_for("GBK"), UTF_8));
        assert_eq!(resolve_encoding(Some("bad"), b"").unwrap_err(), "Unsupported encoding: \"bad\"");
        assert_eq!(resolve_encoding(Some("UTF-16 LE"), b"").unwrap().encoding, "utf-16-le");
        assert_eq!(resolve_encoding(None, b"plain").unwrap().encoding, "utf-8");
        assert_eq!(bom_length(b"\xef\xbb\xbfabc", "utf_8"), 3);
        assert_eq!(bom_length(b"\xff\xfea\0", "utf-16-le"), 2);
        assert_eq!(bom_length(b"\xfe\xff\0a", "UTF-16 BE"), 2);
        assert_eq!(bom_length(b"plain", "utf-8"), 0);
        assert_eq!(list_encoding_options().len(), SUPPORTED_ENCODINGS.len());
    }

    #[test]
    fn source_file_line_methods_match_legacy_for_all_encodings() {
        for spec in SUPPORTED_ENCODINGS {
            let alias = ALIAS_TABLE
                .iter()
                .find(|(_, id)| *id == spec.id)
                .map(|(k, _)| *k)
                .unwrap_or(spec.id);
            let fixture = encoding_rs_for(spec.id)
                .encode("alpha\r\nbeta\rline")
                .0
                .into_owned();
            let source =
                SourceFile::from_memory("fixture.log", fixture.clone(), Some(alias), 1).unwrap();
            assert_eq!(source.encoding, spec.id);
            assert_eq!(source.encoding_label, spec.label);
            for bytes in sample_bytes(spec.id) {
                let expected_trim = legacy_trim_line_cr(&bytes, spec.id);
                assert_eq!(
                    source.line_content_bytes(&bytes),
                    expected_trim,
                    "line_content_bytes id={}",
                    spec.id
                );
                let expected_text = legacy_decode_cow(expected_trim, spec.id).into_owned();
                let cow = source.decode_cow(&bytes);
                assert_eq!(cow, expected_text, "decode_cow id={}", spec.id);
                assert_eq!(
                    source.decode_line(&bytes),
                    expected_text,
                    "decode_line id={}",
                    spec.id
                );
            }
            if spec.id == "utf-8" {
                assert!(matches!(
                    source.decode_cow(b"valid borrowed\r"),
                    Cow::Borrowed(_)
                ));
                assert!(matches!(
                    source.decode_cow(b"bad \xff end"),
                    Cow::Owned(_)
                ));
            }
        }
    }

    #[test]
    fn bom_and_utf16_detection() {
        assert_eq!(detect_encoding(b"\xef\xbb\xbfhello").encoding, "utf-8");
        assert_eq!(detect_encoding(b"\xff\xfea\0b\0").encoding, "utf-16-le");
        assert_eq!(detect_encoding(b"\xfe\xff\0a\0b").encoding, "utf-16-be");
        assert_eq!(detect_encoding(b"a\0b\0c\0").encoding, "utf-16-le");
    }

    #[test]
    fn gbk_short_sample_detection() {
        let bytes: [u8; 31] = [
            180, 237, 206, 243, 200, 213, 214, 190, 188, 199, 194, 188, 32, 214, 208, 206, 196,
            196, 218, 200, 221, 32, 181, 199, 194, 188, 202, 167, 176, 220, 10,
        ];
        let det = detect_encoding(&bytes);
        let phrase = GBK
            .encode("2026-12-26 10:00:00 ERROR 数据库连接失败\n")
            .0
            .into_owned();
        assert_eq!(detect_encoding(&phrase).encoding, "gbk");
        assert_eq!(det.encoding, "gbk");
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

    #[test]
    fn detects_cjk_encodings_across_long_and_short_samples() {
        let base = "2026-12-14 10:00:00 ERROR 错误 中文搜索 alpha\n2026-12-14 10:00:01 INFO 正常 中文搜索 beta\n";
        let big5_text = (0..10)
            .map(|i| format!("2026-12-14 10:00:0{i} 錯誤 中文記錄 使用者登入失敗 {i}\n"))
            .collect::<String>();
        assert_eq!(detect_encoding(&BIG5.encode(&big5_text).0).encoding, "big5");

        let sjis_text = (0..10)
            .map(|i| format!("2026-12-14 10:00:0{i} エラー ログ情報 ユーザーログイン失敗 {i}\n"))
            .collect::<String>();
        assert_eq!(
            detect_encoding(&SHIFT_JIS.encode(&sjis_text).0).encoding,
            "shift_jis"
        );

        let eucjp_text = (0..10)
            .map(|i| format!("2026-12-14 10:00:0{i} エラー ログ情報 ユーザーログイン失敗 {i}\n"))
            .collect::<String>();
        assert_eq!(
            detect_encoding(&EUC_JP.encode(&eucjp_text).0).encoding,
            "euc-jp"
        );

        let euckr_text = (0..10)
            .map(|i| format!("2026-12-14 10:00:0{i} 오류 로그 정보 사용자 로그인 실패 {i}\n"))
            .collect::<String>();
        assert_eq!(
            detect_encoding(&EUC_KR.encode(&euckr_text).0).encoding,
            "euc-kr"
        );

        for (text, expected) in [("中文测试\n", "gbk"), ("错误 ERROR\n", "gbk")] {
            assert_eq!(detect_encoding(&GBK.encode(text).0).encoding, expected, "{text}");
        }
        assert_eq!(detect_encoding(&BIG5.encode("中文測試\n").0).encoding, "big5");
        assert_eq!(
            detect_encoding(&SHIFT_JIS.encode("エラー\n").0).encoding,
            "shift_jis"
        );
        assert_eq!(detect_encoding(&EUC_KR.encode("오류\n").0).encoding, "euc-kr");

        let gb_text = "2026-12-14 10:00:00 ERROR 错误 𠀀 中文搜索\n2026-12-14 10:00:01 INFO 正常\n";
        assert_eq!(
            detect_encoding(&GB18030.encode(gb_text).0).encoding,
            "gb18030"
        );
        assert_eq!(detect_encoding(&GBK.encode(base).0).encoding, "gbk");
        assert_eq!(
            detect_encoding(&GBK.encode("错误 警告 日志 测试 中文 内容\n").0).encoding,
            "gbk"
        );
    }

    #[test]
    fn decode_preserves_embedded_bom_characters() {
        // 文件级 BOM 由 LineIndex/SourceFile 在起点跳过；解码器面对的是行内容片段，
        // 行首 U+FEFF（合并日志分段的 BOM、双重 BOM 或合法零宽字符）必须保留。
        assert_eq!(
            decode_bytes(b"\xef\xbb\xbfERROR line", "utf-8"),
            "\u{feff}ERROR line"
        );
        assert_eq!(
            decode_cow(b"\xef\xbb\xbfERROR line", "utf-8"),
            "\u{feff}ERROR line"
        );
        let le: Vec<u8> = "\u{feff}ERROR"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        assert_eq!(decode_bytes(&le, "utf-16-le"), "\u{feff}ERROR");
        let be: Vec<u8> = "\u{feff}ERROR"
            .encode_utf16()
            .flat_map(u16::to_be_bytes)
            .collect();
        assert_eq!(decode_bytes(&be, "utf-16-be"), "\u{feff}ERROR");
    }

    #[test]
    fn trim_line_cr_handles_empty_single_and_double_byte_encodings() {
        assert_eq!(trim_line_cr(b"", "utf-8"), b"");
        assert_eq!(trim_line_cr(b"line", "utf-8"), b"line");
        assert_eq!(trim_line_cr(b"line\r", "utf-8"), b"line");
        assert_eq!(trim_line_cr(b"line\r", "gbk"), b"line");
        assert_eq!(trim_line_cr(b"\r", "windows-1252"), b"");
        // UTF-16 仅在完整结尾 CR 码元时才剥离，不误删普通字节
        assert_eq!(trim_line_cr(b"A\0\r\0", "utf-16-le"), b"A\0");
        assert_eq!(trim_line_cr(b"\0A\0\r", "utf-16-be"), b"\0A");
        assert_eq!(trim_line_cr(b"A\0\r", "utf-16-le"), b"A\0\r");
        assert_eq!(trim_line_cr(b"\r\0A\0", "utf-16-le"), b"\r\0A\0");
    }
}

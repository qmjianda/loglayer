"""统一的日志编码注册表、检测、解码与行偏移扫描。

核心约束：
- 编码 id 是稳定的 API/会话值；前端展示只使用 label。
- 行边界由编码的 line_break 字节序列决定（UTF-16 为两字节）。
- BOM 在行索引层跳过（offsets[0] = BOM 长度），解码器不需要 -sig 变体。
- UTF-8 无 BOM 走零检测开销快速路径；其余交给 chardet 5.2。
"""
from __future__ import annotations

import array
import codecs
import re
from dataclasses import dataclass

import chardet
from chardet.chardistribution import (
    Big5DistributionAnalysis,
    EUCJPDistributionAnalysis,
    EUCKRDistributionAnalysis,
    GB2312DistributionAnalysis,
    SJISDistributionAnalysis,
)

DETECTION_SAMPLE_BYTES = 65536
_CJK_ENCODING_IDS = frozenset(
    {"gbk", "gb18030", "big5", "shift_jis", "euc-jp", "euc-kr"}
)
_CJK_SCORERS = (
    ("gbk", "gbk", GB2312DistributionAnalysis),
    ("gb18030", "gb18030", GB2312DistributionAnalysis),
    ("big5", "big5", Big5DistributionAnalysis),
    ("shift_jis", "shift_jis", SJISDistributionAnalysis),
    ("euc-jp", "euc_jp", EUCJPDistributionAnalysis),
    ("euc-kr", "cp949", EUCKRDistributionAnalysis),
)


@dataclass(frozen=True)
class EncodingInfo:
    id: str
    label: str
    python_codec: str
    rg_encoding: str | None
    line_break: bytes
    bom: bytes = b""
    aliases: tuple[str, ...] = ()

    @property
    def ascii_compatible(self) -> bool:
        return self.line_break == b"\n"


@dataclass(frozen=True)
class DetectionResult:
    encoding: str
    source: str
    confidence: float | None = None


SUPPORTED_ENCODINGS: tuple[EncodingInfo, ...] = (
    EncodingInfo(
        id="utf-8",
        label="UTF-8",
        python_codec="utf-8",
        rg_encoding=None,
        line_break=b"\n",
        bom=b"\xef\xbb\xbf",
        aliases=("utf8", "utf_8", "utf8sig", "utf-8-sig", "ascii", "us-ascii"),
    ),
    EncodingInfo(
        id="utf-16-le",
        label="UTF-16 LE",
        python_codec="utf-16-le",
        rg_encoding="utf-16le",
        line_break=b"\n\x00",
        bom=b"\xff\xfe",
        aliases=("utf16le", "utf_16_le", "utf-16le"),
    ),
    EncodingInfo(
        id="utf-16-be",
        label="UTF-16 BE",
        python_codec="utf-16-be",
        rg_encoding="utf-16be",
        line_break=b"\x00\n",
        bom=b"\xfe\xff",
        aliases=("utf16be", "utf_16_be", "utf-16be"),
    ),
    EncodingInfo(
        id="gbk",
        label="GBK",
        python_codec="gbk",
        rg_encoding="gbk",
        line_break=b"\n",
        aliases=("gb2312", "gb_2312-80", "cp936", "x-gbk", "gbk"),
    ),
    EncodingInfo(
        id="gb18030",
        label="GB18030",
        python_codec="gb18030",
        rg_encoding="gb18030",
        line_break=b"\n",
        aliases=("gb-18030", "gb18030"),
    ),
    EncodingInfo(
        id="big5",
        label="Big5",
        python_codec="big5",
        rg_encoding="big5",
        line_break=b"\n",
        aliases=("big5-hkscs", "big5hkscs", "cp950", "csbig5", "big5"),
    ),
    EncodingInfo(
        id="shift_jis",
        label="Shift_JIS",
        python_codec="shift_jis",
        rg_encoding="shift_jis",
        line_break=b"\n",
        aliases=("shiftjis", "shift-jis", "sjis", "cp932", "windows-31j", "ms932", "x-sjis"),
    ),
    EncodingInfo(
        id="euc-jp",
        label="EUC-JP",
        python_codec="euc_jp",
        rg_encoding="euc-jp",
        line_break=b"\n",
        aliases=("eucjp", "euc_jp", "x-euc-jp"),
    ),
    EncodingInfo(
        id="euc-kr",
        label="EUC-KR",
        python_codec="cp949",
        rg_encoding="euc-kr",
        line_break=b"\n",
        aliases=("euckr", "euc_kr", "cp949", "windows-949", "ks_c_5601-1987", "ksc5601"),
    ),
    EncodingInfo(
        id="windows-1252",
        label="Windows-1252",
        python_codec="cp1252",
        rg_encoding="windows-1252",
        line_break=b"\n",
        aliases=(
            "cp1252",
            "windows1252",
            "latin1",
            "latin-1",
            "iso-8859-1",
            "iso8859-1",
            "iso_8859_1",
        ),
    ),
    EncodingInfo(
        id="windows-1251",
        label="Windows-1251",
        python_codec="cp1251",
        rg_encoding="windows-1251",
        line_break=b"\n",
        aliases=("cp1251", "windows1251"),
    ),
)


def _alias_key(value: str) -> str:
    return value.strip().lower().replace("_", "").replace("-", "").replace(" ", "")


_BY_ID = {item.id: item for item in SUPPORTED_ENCODINGS}
_ALIASES: dict[str, str] = {}
for _item in SUPPORTED_ENCODINGS:
    _ALIASES[_alias_key(_item.id)] = _item.id
    _ALIASES[_alias_key(_item.python_codec)] = _item.id
    for _alias in _item.aliases:
        _ALIASES[_alias_key(_alias)] = _item.id


def normalize_encoding(name: object) -> str | None:
    """把 API/用户/检测器返回的编码名归一化为稳定 id；未知返回 None。"""
    if not isinstance(name, str):
        return None
    key = _alias_key(name)
    if not key:
        return None
    return _ALIASES.get(key)


def get_encoding_info(encoding: str) -> EncodingInfo:
    canonical = normalize_encoding(encoding)
    if canonical is None:
        raise ValueError(f"Unsupported encoding: {encoding!r}")
    return _BY_ID[canonical]


def list_encoding_options() -> list[dict]:
    """供 API/前端使用的受支持编码列表（不含 BOM 与内部细节）。"""
    return [{"id": item.id, "label": item.label} for item in SUPPORTED_ENCODINGS]


def rg_encoding_for(encoding: str) -> str | None:
    return get_encoding_info(encoding).rg_encoding


def line_break_for(encoding: str) -> bytes:
    return get_encoding_info(encoding).line_break


def is_ascii_compatible(encoding: str) -> bool:
    return get_encoding_info(encoding).ascii_compatible


def bom_length(sample: bytes, encoding: str) -> int:
    spec = get_encoding_info(encoding)
    if spec.bom and sample.startswith(spec.bom):
        return len(spec.bom)
    return 0


def decode_bytes(data: bytes, encoding: str = "utf-8", errors: str = "replace") -> str:
    spec = get_encoding_info(encoding)
    return data.decode(spec.python_codec, errors=errors)


def resolve_encoding(requested: str | None, sample: bytes) -> DetectionResult:
    """解析显式/自动编码请求。无效显式编码抛 ValueError。"""
    if requested is None or requested == "" or requested == "auto":
        return detect_encoding(sample)
    canonical = normalize_encoding(requested)
    if canonical is None:
        raise ValueError(f"Unsupported encoding: {requested!r}")
    return DetectionResult(canonical, "user", 1.0)


def _valid_utf8_prefix(sample: bytes) -> bool:
    try:
        codecs.getincrementaldecoder("utf-8")().decode(sample, final=False)
        return True
    except (UnicodeDecodeError, LookupError):
        return False


def _strict_prefix_decode(sample: bytes, encoding: str) -> bool:
    try:
        codecs.getincrementaldecoder(encoding)().decode(sample, final=False)
        return True
    except (UnicodeDecodeError, LookupError):
        return False


def _detect_utf16_without_bom(sample: bytes) -> str | None:
    if len(sample) < 4:
        return None
    pairs = len(sample) // 2
    threshold = max(2, int(pairs * 0.1))
    even_nuls = sample[0::2].count(0)
    odd_nuls = sample[1::2].count(0)
    if odd_nuls >= threshold and odd_nuls > even_nuls * 8:
        return "utf-16-le"
    if even_nuls >= threshold and even_nuls > odd_nuls * 8:
        return "utf-16-be"
    return None


def _normalize_detected_name(raw: object) -> str | None:
    if not isinstance(raw, str) or not raw.strip():
        return None
    canonical = normalize_encoding(raw)
    if canonical is not None:
        return canonical
    lowered = raw.strip().lower().replace("_", "-")
    if lowered.startswith("gb"):
        return "gbk"
    if lowered.startswith(("windows-125", "cp125", "iso-8859")):
        if "1251" in lowered:
            return "windows-1251"
        return "windows-1252"
    return None


def _score_cjk_candidate(sample: bytes) -> tuple[str, tuple[float, float, int]] | None:
    """用 chardet 的 CJK 字频分布模型给短样本候选编码打分（GBK/日韩/繁体）。

    chardet 对很短的 CJK 样本常给出低置信度或误判为单字节编码；
    这里按各候选解码后的常用字频率比例、模型置信度与字符数比较，
    同分保持 GBK → Big5 → Shift_JIS → EUC-JP → EUC-KR 的稳定优先级。
    """
    best: tuple[tuple[float, float, int, int], str] | None = None
    for priority, (encoding_id, codec, analysis_cls) in enumerate(_CJK_SCORERS):
        try:
            text = codecs.getincrementaldecoder(codec)().decode(sample, final=False)
        except (UnicodeDecodeError, LookupError):
            continue
        non_ascii = [ch for ch in text if ord(ch) >= 128]
        if not non_ascii:
            continue
        analysis = analysis_cls()
        for ch in non_ascii:
            try:
                encoded = ch.encode(codec)
            except UnicodeEncodeError:
                continue
            if len(encoded) == 2:
                analysis.feed(encoded, 2)
        total = getattr(analysis, "_total_chars", 0)
        freq_chars = getattr(analysis, "_freq_chars", 0)
        freq_ratio = (freq_chars / total) if total else 0.0
        confidence = analysis.get_confidence()
        score = (freq_ratio, confidence, len(non_ascii), -priority)
        if best is None or score > best[0]:
            best = (score, encoding_id)
    if best is None:
        return None
    score, encoding_id = best
    return encoding_id, (score[0], score[1], score[2])


def detect_encoding(sample: bytes) -> DetectionResult:
    """检测样本编码：BOM → UTF-16 无 BOM 启发式 → UTF-8 → chardet + CJK 评分。"""
    if not sample:
        return DetectionResult("utf-8", "fallback", 1.0)

    for encoding, bom in (
        ("utf-8", b"\xef\xbb\xbf"),
        ("utf-16-le", b"\xff\xfe"),
        ("utf-16-be", b"\xfe\xff"),
    ):
        if sample.startswith(bom):
            return DetectionResult(encoding, "bom", 1.0)

    utf16 = _detect_utf16_without_bom(sample)
    if utf16 is not None:
        return DetectionResult(utf16, "utf-16", 0.8)

    if _valid_utf8_prefix(sample):
        return DetectionResult("utf-8", "utf-8", 0.8)

    result = chardet.detect(sample) or {}
    raw_encoding = result.get("encoding")
    confidence = result.get("confidence")
    candidate = _normalize_detected_name(raw_encoding)
    if candidate is not None and candidate in _CJK_ENCODING_IDS and (
        confidence is None or confidence >= 0.3
    ):
        if candidate == "gbk" and not _strict_prefix_decode(sample, "gbk"):
            candidate = "gb18030"
        if candidate in _BY_ID:
            return DetectionResult(candidate, "detected", confidence)

    cjk = _score_cjk_candidate(sample)
    if cjk is not None:
        cjk_encoding, (freq_ratio, cjk_confidence, _chars) = cjk
        if (
            freq_ratio >= 0.5
            or candidate is None
            or not (confidence is not None and confidence >= 0.5)
        ):
            if cjk_encoding == "gbk" and not _strict_prefix_decode(sample, "gbk"):
                cjk_encoding = "gb18030"
            return DetectionResult(cjk_encoding, "detected", max(cjk_confidence, freq_ratio))

    if candidate is not None and (confidence is None or confidence >= 0.3):
        if candidate == "gbk" and not _strict_prefix_decode(sample, "gbk"):
            candidate = "gb18030"
        if candidate in _BY_ID:
            return DetectionResult(candidate, "detected", confidence)
    return DetectionResult("utf-8", "fallback", confidence)


def scan_line_offsets(data, size: int, encoding: str = "utf-8") -> array.array:
    """按编码的行分隔符扫描行起始字节偏移；跳过文件头 BOM。"""
    spec = get_encoding_info(encoding)
    offsets = array.array("Q")
    if size <= 0:
        return offsets
    head = bytes(data[: min(size, 4)])
    skip = bom_length(head, spec.id)
    if skip >= size:
        return offsets
    offsets.append(skip)
    pattern = re.compile(re.escape(spec.line_break))
    for match in pattern.finditer(data, skip):
        offsets.append(match.end())
    if offsets and offsets[-1] >= size:
        offsets.pop()
    return offsets

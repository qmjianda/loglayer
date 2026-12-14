"""编码注册表、检测与行偏移扫描验收测试。"""

import array
import os
import sys

import pytest

sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "backend"))

from loglayer.encoding import (
    SUPPORTED_ENCODINGS,
    decode_bytes,
    detect_encoding,
    get_encoding_info,
    normalize_encoding,
    resolve_encoding,
    scan_line_offsets,
)


SAMPLE_LINES = [
    "2026-12-14 10:00:00 ERROR 错误 中文搜索 alpha",
    "2026-12-14 10:00:01 INFO 正常 中文搜索 beta",
    "2026-12-14 10:05:00 WARN 警告 其他 gamma",
    "2026-12-14 10:10:00 ERROR 错误 中文搜索 delta",
]
SAMPLE_TEXT = "\n".join(SAMPLE_LINES) + "\n"


def test_supported_encoding_registry_is_complete_and_unique():
    ids = [item.id for item in SUPPORTED_ENCODINGS]
    assert len(ids) == len(set(ids))
    required = {
        "utf-8",
        "utf-16-le",
        "utf-16-be",
        "gbk",
        "gb18030",
        "big5",
        "shift_jis",
        "euc-jp",
        "euc-kr",
        "windows-1252",
    }
    assert required.issubset(set(ids))
    for item in SUPPORTED_ENCODINGS:
        assert item.label
        assert item.python_codec
        assert item.line_break
        assert item.aliases is not None
    assert get_encoding_info("utf-8").rg_encoding is None
    assert get_encoding_info("utf-16-le").rg_encoding == "utf-16le"
    assert get_encoding_info("utf-16-be").rg_encoding == "utf-16be"
    assert get_encoding_info("gbk").rg_encoding == "gbk"
    assert get_encoding_info("gb18030").rg_encoding == "gb18030"


@pytest.mark.parametrize(
    ("alias", "expected"),
    [
        ("UTF-8", "utf-8"),
        ("utf8", "utf-8"),
        ("utf_8", "utf-8"),
        ("gb2312", "gbk"),
        ("cp936", "gbk"),
        ("GB18030", "gb18030"),
        ("utf-16le", "utf-16-le"),
        ("utf_16_le", "utf-16-le"),
        ("utf-16be", "utf-16-be"),
        ("sjis", "shift_jis"),
        ("cp932", "shift_jis"),
        ("cp949", "euc-kr"),
        ("latin1", "windows-1252"),
        ("iso-8859-1", "windows-1252"),
    ],
)
def test_normalize_encoding_aliases(alias, expected):
    assert normalize_encoding(alias) == expected


def test_unknown_encoding_is_rejected():
    assert normalize_encoding("definitely-not-an-encoding") is None
    assert normalize_encoding("") is None
    with pytest.raises(ValueError):
        resolve_encoding("definitely-not-an-encoding", b"hello")


def test_bom_detection_has_priority():
    utf8 = detect_encoding(b"\xef\xbb\xbf" + SAMPLE_TEXT.encode("utf-8"))
    assert utf8.encoding == "utf-8"
    assert utf8.source == "bom"

    le_text = SAMPLE_TEXT.encode("utf-16-le")
    le = detect_encoding(b"\xff\xfe" + le_text)
    assert (le.encoding, le.source) == ("utf-16-le", "bom")

    be_text = SAMPLE_TEXT.encode("utf-16-be")
    be = detect_encoding(b"\xfe\xff" + be_text)
    assert (be.encoding, be.source) == ("utf-16-be", "bom")


@pytest.mark.parametrize(
    ("codec", "expected"),
    [("utf-16-le", "utf-16-le"), ("utf-16-be", "utf-16-be")],
)
def test_utf16_without_bom_heuristic(codec, expected):
    result = detect_encoding(SAMPLE_TEXT.encode(codec))
    assert result.encoding == expected
    assert result.source == "utf-16"


def test_utf8_fast_path():
    utf8 = detect_encoding(SAMPLE_TEXT.encode("utf-8"))
    assert (utf8.encoding, utf8.source) == ("utf-8", "utf-8")
    ascii_result = detect_encoding(b"hello world\nINFO ok\n")
    assert (ascii_result.encoding, ascii_result.source) == ("utf-8", "utf-8")


@pytest.mark.parametrize(
    ("encoding", "expected"),
    [
        ("gbk", "gbk"),
        ("big5", "big5"),
        ("shift_jis", "shift_jis"),
        ("euc-kr", "euc-kr"),
    ],
)
def test_cjk_detection(encoding, expected):
    text = SAMPLE_TEXT
    if encoding == "big5":
        text = "\n".join(
            f"2026-12-14 10:00:0{i} 錯誤 中文記錄 使用者登入失敗 {i}" for i in range(10)
        ) + "\n"
    elif encoding == "shift_jis":
        text = "\n".join(
            f"2026-12-14 10:00:0{i} エラー ログ情報 ユーザーログイン失敗 {i}" for i in range(10)
        ) + "\n"
    elif encoding == "euc-kr":
        text = "\n".join(
            f"2026-12-14 10:00:0{i} 오류 로그 정보 사용자 로그인 실패 {i}" for i in range(10)
        ) + "\n"
    result = detect_encoding(text.encode(encoding))
    assert result.encoding == expected
    assert result.source == "detected"


@pytest.mark.parametrize(
    ("encoding", "text", "expected"),
    [
        ("gbk", "中文测试\n", "gbk"),
        ("gbk", "错误 ERROR\n", "gbk"),
        ("big5", "中文測試\n", "big5"),
        ("shift_jis", "エラー\n", "shift_jis"),
        ("euc-kr", "오류\n", "euc-kr"),
    ],
)
def test_short_cjk_samples_detected(encoding, text, expected):
    result = detect_encoding(text.encode(encoding))
    assert result.encoding == expected


def test_gb18030_four_byte_sequence_detected():
    text = "2026-12-14 10:00:00 ERROR 错误 𠀀 中文搜索\n2026-12-14 10:00:01 INFO 正常\n"
    result = detect_encoding(text.encode("gb18030"))
    assert result.encoding == "gb18030"


def test_empty_sample_falls_back_to_utf8():
    result = detect_encoding(b"")
    assert (result.encoding, result.source) == ("utf-8", "fallback")


def test_explicit_encoding_resolution():
    result = resolve_encoding("utf8", SAMPLE_TEXT.encode("gbk"))
    assert (result.encoding, result.source) == ("utf-8", "user")
    auto = resolve_encoding("auto", SAMPLE_TEXT.encode("gbk"))
    assert auto.encoding == "gbk"


def test_decode_bytes_uses_requested_codec():
    assert decode_bytes("错误\n".encode("gbk"), "gbk") == "错误\n"
    assert decode_bytes("错误\n".encode("utf-16-le"), "utf-16-le") == "错误\n"


def test_scan_line_offsets_utf8_bom_and_utf16():
    utf8_bom = b"\xef\xbb\xbfa\nb\n"
    assert list(scan_line_offsets(utf8_bom, len(utf8_bom), "utf-8")) == [3, 5]

    le = b"\xff\xfe" + "a\nb\n".encode("utf-16-le")
    assert list(scan_line_offsets(le, len(le), "utf-16-le")) == [2, 6]

    be = b"\xfe\xff" + "a\nb\n".encode("utf-16-be")
    assert list(scan_line_offsets(be, len(be), "utf-16-be")) == [2, 6]

    le_no_bom = "a\nb\n".encode("utf-16-le")
    assert list(scan_line_offsets(le_no_bom, len(le_no_bom), "utf-16-le")) == [0, 4]


def test_scan_line_offsets_matches_array_type():
    data = SAMPLE_TEXT.encode("gbk")
    offsets = scan_line_offsets(data, len(data), "gbk")
    assert isinstance(offsets, array.array)
    assert len(offsets) == len(SAMPLE_LINES)

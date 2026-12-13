"""时间戳快速解析与范围比较。

设计目标：
- 常见日志格式走 ``datetime.fromisoformat`` / 手工字段解析，避免逐行
  ``datetime.strptime``（实测慢约 38 倍）；
- 对格式做严格形状校验，保持与旧 ``strptime`` 一致的“能解析/不能解析”边界；
- 为时间索引提供统一的可比较 key（固定宽度字符串或整数），并支持
  字符串模式下的块级剪枝。
"""

from __future__ import annotations

import re
from datetime import datetime, timezone
from functools import lru_cache

# 可由 fromisoformat 快速解析的格式（不包含时区；带 %z 的单独处理）。
_ISO_FORMATS = {
    "%Y-%m-%d %H:%M:%S",
    "%Y-%m-%dT%H:%M:%S",
    "%Y-%m-%d %H:%M:%S.%f",
    "%Y-%m-%dT%H:%M:%S.%f",
    "%Y-%m-%d %H:%M:%S,%f",
    "%Y-%m-%dT%H:%M:%S,%f",
    "%Y-%m-%d %H:%M:%S%z",
    "%Y-%m-%dT%H:%M:%S%z",
    "%Y-%m-%d %H:%M:%S.%f%z",
    "%Y-%m-%dT%H:%M:%S.%f%z",
    "%Y-%m-%d %H:%M:%S,%f%z",
    "%Y-%m-%dT%H:%M:%S,%f%z",
}

# 固定宽度、字典序等于时间序的格式，可用于块级字符串剪枝。
_LEXICOGRAPHIC_FORMATS = {
    "%Y-%m-%d %H:%M:%S": 19,
    "%Y-%m-%dT%H:%M:%S": 19,
    "%H:%M:%S": 8,
}

_OFFSET_WITHOUT_COLON = re.compile(r"([+-]\d{2})(\d{2})$")


@lru_cache(maxsize=4096)
def _strptime_cached(text: str, fmt: str) -> datetime:
    """自定义格式回退；缓存按秒重复的日志时间戳。"""
    return datetime.strptime(text, fmt)


def supports_lexicographic(fmt: str) -> bool:
    return fmt in _LEXICOGRAPHIC_FORMATS


def expected_lexicographic_width(fmt: str) -> int | None:
    return _LEXICOGRAPHIC_FORMATS.get(fmt)


def _validate_iso_shape(text: str, fmt: str) -> str:
    """校验 ISO 形状并返回可交给 fromisoformat 的字符串。

    严格区分 ``T``/空格分隔、逗号/点小数、以及是否允许时区后缀，
    避免 fromisoformat 比 strptime 宽松导致行为漂移。
    """
    if len(text) < 19:
        raise ValueError("timestamp too short")
    if text[4] != "-" or text[7] != "-":
        raise ValueError("invalid date separators")
    if text[13] != ":" or text[16] != ":":
        raise ValueError("invalid time separators")
    separator = "T" if "T" in fmt else " "
    if text[10] != separator:
        raise ValueError("date/time separator mismatch")
    if not text[0:4].isdigit() or not text[5:7].isdigit() or not text[8:10].isdigit():
        raise ValueError("date fields must be digits")
    if not text[11:13].isdigit() or not text[14:16].isdigit() or not text[17:19].isdigit():
        raise ValueError("time fields must be digits")

    cursor = 19
    normalized = text
    has_fraction = ".%f" in fmt or ",%f" in fmt
    if has_fraction:
        if cursor >= len(text) or text[cursor] not in ".,":
            raise ValueError("fraction separator missing")
        fraction_separator = "," if ",%f" in fmt else "."
        if text[cursor] != fraction_separator:
            raise ValueError("fraction separator mismatch")
        fraction_start = cursor + 1
        cursor = fraction_start
        while cursor < len(text) and text[cursor].isdigit():
            cursor += 1
        if cursor == fraction_start:
            raise ValueError("fraction digits missing")
        normalized = text[:fraction_start - 1] + "." + text[fraction_start:]

    rest = text[cursor:]
    if "%z" in fmt:
        if not rest:
            raise ValueError("timezone offset missing")
        if rest not in ("Z", "z"):
            if not re.fullmatch(r"[+-]\d{2}:?\d{2}", rest):
                raise ValueError("invalid timezone offset")
            if ":" not in rest:
                rest = rest[:3] + ":" + rest[3:]
        else:
            rest = "+00:00"
        normalized = normalized[:cursor] + rest
    elif rest:
        # 格式不含时区时，旧 strptime 会因多余后缀失败；这里保持一致。
        raise ValueError("unexpected trailing timestamp data")
    return normalized


def parse_datetime(text: str, fmt: str) -> datetime:
    """解析时间戳；支持内置快速格式，其它格式回退 strptime。"""
    fmt = fmt.strip()
    text = text.strip()
    if fmt in _ISO_FORMATS:
        try:
            normalized = _validate_iso_shape(text, fmt)
        except ValueError:
            # 非常规写法（非补零、1-2 位小数等）交回通用解析，
            # 保持与旧 strptime 相同的可解析边界。
            return _strptime_cached(text, fmt)
        try:
            return datetime.fromisoformat(normalized)
        except ValueError:
            return _strptime_cached(text, fmt)

    if fmt == "%m/%d/%Y %H:%M:%S":
        if (
            len(text) == 19
            and text[2] == "/"
            and text[5] == "/"
            and text[10] == " "
            and text[13] == ":"
            and text[16] == ":"
        ):
            return datetime(
                int(text[6:10]),
                int(text[0:2]),
                int(text[3:5]),
                int(text[11:13]),
                int(text[14:16]),
                int(text[17:19]),
            )
        return _strptime_cached(text, fmt)

    if fmt == "%H:%M:%S":
        if len(text) == 8 and text[2] == ":" and text[5] == ":":
            return datetime(
                1900,
                1,
                1,
                int(text[0:2]),
                int(text[3:5]),
                int(text[6:8]),
            )
        return _strptime_cached(text, fmt)

    if fmt in ("%s", "unix"):
        value = float(text)
        if value > 1e12:  # 毫秒时间戳
            value /= 1000
        return datetime.fromtimestamp(value)

    return _strptime_cached(text, fmt)


def datetime_key(value: datetime) -> int:
    """把 datetime 转成可比较整数；aware 先归一到 UTC。"""
    if value.tzinfo is not None:
        value = value.astimezone(timezone.utc)
    return (
        ((value.toordinal() * 24 + value.hour) * 60 + value.minute) * 60_000_000
        + value.second * 1_000_000
        + value.microsecond
    )


class TimeRangeMatcher:
    """时间范围比较器：同时服务逐行过滤与时间索引。"""

    def __init__(self, fmt: str, start: str | None, end: str | None):
        self.fmt = fmt
        self.start_raw = start or None
        self.end_raw = end or None
        self.start_dt: datetime | None = None
        self.end_dt: datetime | None = None
        self.has_bounds = False
        self.invalid = False
        self.string_mode = False
        self.start_key: str | int | None = None
        self.end_key: str | int | None = None
        self.aware = False

        try:
            if self.start_raw:
                self.start_dt = parse_datetime(self.start_raw, fmt)
            if self.end_raw:
                self.end_dt = parse_datetime(self.end_raw, fmt)
        except Exception:
            # 与 TimeLayer 旧行为一致：任一边界解析失败 => 不做时间过滤。
            self.start_dt = None
            self.end_dt = None
            self.start_raw = None
            self.end_raw = None
            return

        self.has_bounds = self.start_dt is not None or self.end_dt is not None
        if not self.has_bounds:
            return

        start_aware = self.start_dt.tzinfo is not None if self.start_dt else None
        end_aware = self.end_dt.tzinfo is not None if self.end_dt else None
        if start_aware is not None and end_aware is not None and start_aware != end_aware:
            # 旧实现会在比较时抛 TypeError 并排除所有可解析行。
            self.invalid = True
            return
        self.aware = bool(start_aware if start_aware is not None else end_aware)

        width = expected_lexicographic_width(fmt)
        self.string_mode = bool(
            width is not None
            and (self.start_raw is None or len(self.start_raw) == width)
            and (self.end_raw is None or len(self.end_raw) == width)
        )

        if self.string_mode:
            self.start_key = self.start_raw
            self.end_key = self.end_raw
        else:
            self.start_key = datetime_key(self.start_dt) if self.start_dt else None
            self.end_key = datetime_key(self.end_dt) if self.end_dt else None

    def key(self, text: str) -> str | int:
        """索引构建用 key：字符串模式取原文，整数模式解析为可比较整数。"""
        if self.string_mode:
            return text
        value = parse_datetime(text, self.fmt)
        if (value.tzinfo is not None) != self.aware:
            raise ValueError("timezone awareness mismatch")
        return datetime_key(value)

    def contains_key(self, key: str | int) -> bool:
        if self.invalid:
            return False
        if self.start_key is not None and key < self.start_key:
            return False
        if self.end_key is not None and key > self.end_key:
            return False
        return True

    def overlaps_block(self, min_key: str | int, max_key: str | int) -> bool:
        if self.invalid:
            return False
        if self.start_key is not None and max_key < self.start_key:
            return False
        if self.end_key is not None and min_key > self.end_key:
            return False
        return True

    def parse_strict(self, text: str) -> datetime | None:
        try:
            value = parse_datetime(text, self.fmt)
        except Exception:
            return None
        if (value.tzinfo is not None) != self.aware:
            return None
        return value

    def contains_dt(self, value: datetime) -> bool:
        if self.invalid:
            return False
        if self.start_dt is not None and value < self.start_dt:
            return False
        if self.end_dt is not None and value > self.end_dt:
            return False
        return True

    def strict_contains(self, text: str) -> bool:
        value = self.parse_strict(text)
        return value is not None and self.contains_dt(value)

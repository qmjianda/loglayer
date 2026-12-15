"""按块的精确时间范围索引（zone map）。

索引只记录每块的时间戳 min/max 与缺失计数，内存 O(行数/块大小)；
查询时先按块剪枝，再对候选行做严格解析与比较，因此对有序、乱序、
缺失时间戳的日志都能得到与全量逐行扫描一致的结果。
"""

from __future__ import annotations

import array
import re
from dataclasses import dataclass
from typing import Callable

from .time_parse import TimeRangeMatcher

BLOCK_SIZE = 1024
PREFIX_BYTES = 128


@dataclass
class _Block:
    min_key: str | int | None = None
    max_key: str | int | None = None
    parsed: int = 0
    missing: int = 0


def _compile_bytes_pattern(pattern: re.Pattern) -> re.Pattern | None:
    """把 ASCII 时间正编译为 bytes 版本，避免为每行解码/切整行。"""
    if pattern.flags & re.IGNORECASE:
        return None
    if not isinstance(pattern.pattern, str):
        return None
    if "$" in pattern.pattern or "\\Z" in pattern.pattern:
        # 前缀截断会改变末尾锚点语义，保守回退
        return None
    try:
        return re.compile(
            pattern.pattern.encode("utf-8"), pattern.flags & ~re.UNICODE
        )
    except (re.error, UnicodeEncodeError):
        return None




def match_timestamp_text(match: re.Match) -> str | bytes:
    """提取时间戳文本：有捕获组取 group(1)，无捕获组取整个匹配。"""
    return match.group(1) if match.re.groups else match.group(0)

def _read_key(
    reader,
    index: int,
    pattern: re.Pattern,
    bytes_pattern: re.Pattern | None,
    prefix_mode: bool,
    key_of: Callable[[str], str | int],
) -> str | int | None:
    """读取一行并返回时间 key；无匹配或解析失败返回 None。"""
    if prefix_mode:
        assert bytes_pattern is not None
        prefix, complete = reader.read_prefix(index, PREFIX_BYTES)
        match = bytes_pattern.search(prefix)
        if match is not None and not complete and match.end() == len(prefix):
            # 匹配可能被前缀截断，回退整行
            match = None
        if match is None and not complete:
            full = reader.read_line_bytes(index)
            match = bytes_pattern.search(full)
        if match is None:
            return None
        try:
            return key_of(
                match_timestamp_text(match).decode("utf-8", errors="ignore")
            )
        except Exception:
            return None

    line = reader.read_line(index)
    match = pattern.search(line)
    if match is None:
        return None
    try:
        return key_of(match_timestamp_text(match))
    except Exception:
        return None


class TimeRangeIndex:
    """块级时间范围索引；构建一次，可服务同一格式下的多个 start/end 查询。"""

    def __init__(
        self,
        blocks: list[_Block],
        block_size: int,
        total_lines: int,
        sorted_timestamps: bool,
        last_key: str | int | None = None,
    ):
        self.blocks = blocks
        self.block_size = block_size
        self.total_lines = total_lines
        self.sorted = sorted_timestamps
        self.last_key = last_key

    @property
    def block_count(self) -> int:
        return len(self.blocks)

    @classmethod
    def build(
        cls,
        reader,
        pattern: re.Pattern,
        matcher: TimeRangeMatcher,
        block_size: int = BLOCK_SIZE,
        cancel: Callable[[], bool] | None = None,
        progress: Callable[[float], None] | None = None,
    ) -> "TimeRangeIndex | None":
        total = int(getattr(reader, "line_count", 0))
        if matcher.invalid:
            return cls([], block_size, total, True)

        block_count = (total + block_size - 1) // block_size if total else 0
        blocks = [_Block() for _ in range(block_count)]
        previous_key: str | int | None = None
        sorted_timestamps = True

        bytes_pattern = _compile_bytes_pattern(pattern)
        prefix_mode = (
            bytes_pattern is not None
            and getattr(reader, "byte_searchable", True)
            and hasattr(reader, "read_prefix")
        )
        key_of = matcher.key

        block_index = 0
        block = blocks[0] if blocks else None
        block_min: str | int | None = None
        block_max: str | int | None = None
        block_parsed = 0
        block_missing = 0
        next_block_end = block_size
        next_progress = 100_000

        for index in range(total):
            if index == next_block_end:
                assert block is not None
                block.min_key = block_min
                block.max_key = block_max
                block.parsed = block_parsed
                block.missing = block_missing
                block_index += 1
                block = blocks[block_index]
                block_min = block_max = None
                block_parsed = block_missing = 0
                next_block_end += block_size

            if index and index % 4096 == 0 and cancel is not None and cancel():
                return None

            key = _read_key(reader, index, pattern, bytes_pattern, prefix_mode, key_of)

            if key is None:
                block_missing += 1
            else:
                if block_parsed == 0:
                    block_min = block_max = key
                else:
                    if key < block_min:  # type: ignore[operator]
                        block_min = key
                    if key > block_max:  # type: ignore[operator]
                        block_max = key
                block_parsed += 1
                if previous_key is not None and key < previous_key:  # type: ignore[operator]
                    sorted_timestamps = False
                previous_key = key

            if progress is not None and index + 1 == next_progress:
                progress(min(99.0, (index + 1) * 100.0 / max(1, total)))
                next_progress += 100_000

        if block is not None:
            block.min_key = block_min
            block.max_key = block_max
            block.parsed = block_parsed
            block.missing = block_missing

        if progress is not None:
            progress(100.0)
        return cls(
            blocks,
            block_size,
            total,
            sorted_timestamps,
            last_key=previous_key,
        )

    def extend(
        self,
        reader,
        pattern: re.Pattern,
        matcher: TimeRangeMatcher,
        cancel: Callable[[], bool] | None = None,
        progress: Callable[[float], None] | None = None,
    ) -> bool:
        """只扫描新增行扩展索引；取消/失败时不修改原索引。"""
        total = int(getattr(reader, "line_count", 0))
        old_total = self.total_lines
        if total <= old_total or matcher.invalid:
            return False

        bytes_pattern = _compile_bytes_pattern(pattern)
        prefix_mode = (
            bytes_pattern is not None
            and getattr(reader, "byte_searchable", True)
            and hasattr(reader, "read_prefix")
        )
        key_of = matcher.key

        # 浅拷贝块列表；仅复制可能被继续填充的最后一个部分块，取消时原索引不变
        blocks = list(self.blocks)
        if blocks and old_total % self.block_size:
            last = blocks[-1]
            blocks[-1] = _Block(last.min_key, last.max_key, last.parsed, last.missing)

        previous_key = self.last_key
        sorted_timestamps = self.sorted
        next_progress = old_total + 100_000
        added = max(1, total - old_total)

        for index in range(old_total, total):
            if index and index % 4096 == 0 and cancel is not None and cancel():
                return False

            block_index = index // self.block_size
            if block_index >= len(blocks):
                blocks.append(_Block())
            block = blocks[block_index]

            key = _read_key(reader, index, pattern, bytes_pattern, prefix_mode, key_of)
            if key is None:
                block.missing += 1
            else:
                if block.parsed == 0:
                    block.min_key = block.max_key = key
                else:
                    if key < block.min_key:  # type: ignore[operator]
                        block.min_key = key
                    if key > block.max_key:  # type: ignore[operator]
                        block.max_key = key
                block.parsed += 1
                if previous_key is not None and key < previous_key:  # type: ignore[operator]
                    sorted_timestamps = False
                previous_key = key

            if progress is not None and index + 1 == next_progress:
                progress(min(99.0, (index + 1 - old_total) * 100.0 / added))
                next_progress += 100_000

        self.blocks = blocks
        self.total_lines = total
        self.sorted = sorted_timestamps
        self.last_key = previous_key
        if progress is not None:
            progress(100.0)
        return True

    def query(
        self,
        reader,
        pattern: re.Pattern,
        matcher: TimeRangeMatcher,
        include_missing: bool = False,
        start_line: int = 0,
        end_line: int | None = None,
        cancel: Callable[[], bool] | None = None,
        progress: Callable[[float], None] | None = None,
    ) -> "array.array | None":
        result = array.array("I")
        total = self.total_lines
        if total <= 0 or not self.blocks:
            return result

        start = max(0, min(int(start_line), total))
        stop = total if end_line is None else max(start, min(int(end_line), total))
        if stop <= start:
            return result

        first_block = start // self.block_size
        last_block = (stop - 1) // self.block_size
        scanned_blocks = 0
        for block_index in range(first_block, last_block + 1):
            if cancel is not None and cancel():
                return None
            block = self.blocks[block_index]
            if block.parsed == 0:
                if not include_missing or block.missing == 0:
                    continue
                # 整块都没有可解析时间戳：include_missing 时仍需逐行确认。
            elif not matcher.overlaps_block(block.min_key, block.max_key):  # type: ignore[arg-type]
                if not include_missing or block.missing == 0:
                    continue

            line_start = max(start, block_index * self.block_size)
            line_end = min(stop, (block_index + 1) * self.block_size)
            for line_index in range(line_start, line_end):
                if cancel is not None and cancel():
                    return None
                line = reader.read_line(line_index)
                match = pattern.search(line)
                if match is None:
                    if include_missing:
                        result.append(line_index)
                    continue
                value = matcher.parse_strict(match_timestamp_text(match))
                if value is None:
                    if include_missing:
                        result.append(line_index)
                    continue
                if matcher.contains_dt(value):
                    result.append(line_index)

            scanned_blocks += 1
            if progress is not None and scanned_blocks % 256 == 0:
                progress(min(99.0, (block_index + 1) * 100.0 / max(1, last_block + 1)))

        if progress is not None:
            progress(100.0)
        return result

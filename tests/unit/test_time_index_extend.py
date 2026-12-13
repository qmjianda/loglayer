"""时间索引 append-only 扩展验收测试（time-index-append-reuse）。"""

from __future__ import annotations

import os
import re
import sys
from datetime import datetime, timedelta

sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "..", "backend"))

from loglayer.time_index import TimeRangeIndex
from loglayer.time_parse import TimeRangeMatcher

PATTERN = r"^(\d{4}-\d{2}-\d{2}\s+\d{2}:\d{2}:\d{2})"
FMT = "%Y-%m-%d %H:%M:%S"
BASE = datetime(2024, 1, 15, 10, 0, 0)


class CountingReader:
    """同时提供 read_prefix/read_line 的计数 reader。"""

    def __init__(self, lines):
        self.lines = lines
        self.line_count = len(lines)
        self.reads = []

    def read_prefix(self, index, max_bytes):
        self.reads.append(index)
        raw = self.lines[index].encode("utf-8")
        return raw[:max_bytes], len(raw) <= max_bytes

    def read_line_bytes(self, index):
        self.reads.append(index)
        return self.lines[index].encode("utf-8")

    def read_line(self, index):
        self.reads.append(index)
        return self.lines[index]


def _line(offset: int) -> str:
    return (BASE + timedelta(seconds=offset)).strftime(FMT) + f" line {offset}"


def _lines(count: int, start: int = 0, missing: set[int] | None = None) -> list[str]:
    missing = missing or set()
    return [
        "stack trace without timestamp" if i in missing else _line(i)
        for i in range(start, start + count)
    ]


def _matcher(start="2024-01-15 10:05:00", end="2024-01-15 10:40:00"):
    return TimeRangeMatcher(FMT, start, end)


def _query(index, reader, matcher, **kwargs):
    return list(index.query(reader, re.compile(PATTERN), matcher, **kwargs))


def test_extend_reads_only_appended_lines():
    old_lines = _lines(1500)
    new_lines = old_lines + _lines(600, start=1500)
    old_reader = CountingReader(old_lines)
    new_reader = CountingReader(new_lines)
    matcher = _matcher()

    index = TimeRangeIndex.build(old_reader, re.compile(PATTERN), matcher)
    assert index is not None
    assert index.total_lines == 1500

    assert index.extend(new_reader, re.compile(PATTERN), matcher) is True

    assert index.total_lines == 2100
    assert new_reader.reads, "extend 应读取新增行"
    assert all(i >= 1500 for i in new_reader.reads), (
        f"extend 不得读取旧行: {[i for i in new_reader.reads if i < 1500][:10]}"
    )


def test_extend_matches_full_build_with_partial_block():
    old_lines = _lines(1500, missing={10, 1200})
    all_lines = old_lines + _lines(600, start=1500, missing={1700})
    matcher = _matcher()

    index = TimeRangeIndex.build(CountingReader(old_lines), re.compile(PATTERN), matcher)
    assert index is not None
    reader = CountingReader(all_lines)
    assert index.extend(reader, re.compile(PATTERN), matcher) is True

    full = TimeRangeIndex.build(CountingReader(all_lines), re.compile(PATTERN), matcher)
    assert full is not None
    assert index.block_count == (2100 + 1023) // 1024

    for kwargs in (
        {},
        {"start_line": 100, "end_line": 3000},
        {"start_line": 1024, "end_line": 2048},
        {"include_missing": True},
        {"include_missing": True, "start_line": 1500, "end_line": 2100},
    ):
        assert _query(index, reader, matcher, **kwargs) == _query(
            full, reader, matcher, **kwargs
        ), f"扩展与全量结果不一致: {kwargs}"


def test_extend_detects_unsorted_append():
    old_lines = _lines(1500)
    appended = old_lines + [
        "2024-01-15 09:00:00 out of order",
        "2024-01-15 10:30:00 normal",
    ]
    matcher = _matcher()

    index = TimeRangeIndex.build(CountingReader(old_lines), re.compile(PATTERN), matcher)
    assert index is not None
    assert index.sorted is True

    assert index.extend(CountingReader(appended), re.compile(PATTERN), matcher) is True

    full = TimeRangeIndex.build(CountingReader(appended), re.compile(PATTERN), matcher)
    assert full is not None
    assert index.sorted is False
    assert index.sorted == full.sorted


def test_cancelled_extend_keeps_original_index():
    old_lines = _lines(4000, missing={42})
    all_lines = old_lines + _lines(2000, start=4000)
    matcher = _matcher()

    index = TimeRangeIndex.build(CountingReader(old_lines), re.compile(PATTERN), matcher)
    assert index is not None
    old_blocks = index.block_count
    old_last_key = index.last_key
    old_result = _query(index, CountingReader(old_lines), matcher, include_missing=True)

    reader = CountingReader(all_lines)

    def cancel():
        # 扩展在读取 index 前检查取消；读到 4095 说明下一次检查应中止
        return bool(reader.reads) and reader.reads[-1] >= 4095

    assert index.extend(reader, re.compile(PATTERN), matcher, cancel=cancel) is False
    assert index.total_lines == 4000
    assert index.block_count == old_blocks
    assert index.last_key == old_last_key
    assert _query(index, CountingReader(old_lines), matcher, include_missing=True) == old_result

    # 取消后重试不得重复累计
    retry = CountingReader(all_lines)
    assert index.extend(retry, re.compile(PATTERN), matcher) is True
    full = TimeRangeIndex.build(CountingReader(all_lines), re.compile(PATTERN), matcher)
    assert full is not None
    for kwargs in ({}, {"include_missing": True}, {"start_line": 3990, "end_line": 4100}):
        assert _query(index, retry, matcher, **kwargs) == _query(
            full, retry, matcher, **kwargs
        )

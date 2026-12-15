"""TIME_RANGE 自定义正则捕获组安全验收测试。"""

import re

from loglayer.builtin.time import TimeLayer
from loglayer.time_index import TimeRangeIndex
from loglayer.time_parse import TimeRangeMatcher


class ListReader:
    """最小 LineReader 协议实现，强制走非 bytes 前缀路径。"""

    def __init__(self, lines):
        self.lines = lines
        self.line_count = len(lines)
        self.byte_searchable = False

    def read_line(self, index: int) -> str:
        return self.lines[index]


def _layer(pattern: str) -> TimeLayer:
    return TimeLayer(
        {
            "pattern": pattern,
            "format": "%Y-%m-%d",
            "start": "2025-01-01",
            "end": "2025-12-31",
        }
    )


def test_no_capture_group_direct_filter_does_not_raise():
    layer = _layer(r"\d{4}-\d{2}-\d{2}")

    assert layer.filter_line("2025-06-01 INFO inside") is True
    assert layer.filter_line("2024-12-31 INFO before") is False
    assert layer.filter_line("plain line without date") is False


def test_no_capture_group_time_index_matches_direct_filter():
    lines = [
        "2025-06-01 INFO inside",
        "2024-12-31 INFO before",
        "plain line without date",
        "2025-12-31 INFO boundary",
    ]
    reader = ListReader(lines)
    pattern = re.compile(r"\d{4}-\d{2}-\d{2}")
    matcher = TimeRangeMatcher("%Y-%m-%d", "2025-01-01", "2025-12-31")

    index = TimeRangeIndex.build(reader, pattern, matcher)
    assert index is not None
    indices = index.query(reader, pattern, matcher)
    assert indices is not None
    assert list(indices) == [0, 3]

    layer = _layer(r"\d{4}-\d{2}-\d{2}")
    assert [i for i, line in enumerate(lines) if layer.filter_line(line, index=i)] == [0, 3]


def test_capture_group_behavior_is_unchanged():
    layer = _layer(r"^(\d{4}-\d{2}-\d{2})")

    assert layer.filter_line("2025-06-01 INFO inside") is True
    assert layer.filter_line("2024-12-31 INFO before") is False

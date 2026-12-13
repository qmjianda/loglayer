"""时间过滤性能变更（time-filter-performance）验收测试。

先写行为契约，再实现：
- 时间解析/过滤结果与逐行 strptime 参考实现一致；
- 自动检测格式图层配置真正生效；
- 时间索引可跨范围复用、预过滤不逐行回调时间层；
- 与其它 logic 图层、搜索、增量 watch 组合正确。
"""

from __future__ import annotations

import array
import json
import mmap
import os
import re
import sys
import threading
import time
from datetime import datetime

import pytest

sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "..", "backend"))

from loglayer.builtin.filter import FilterLayer as NativeTextFilter
from loglayer.builtin.time import TimeLayer
from loglayer.builtin.time_range import TimeRangeFilterLayer
from loglayer.bridge import PipelineWorker
from loglayer.bridge.line_reader import LineReader
from loglayer.core import FilterLayer, LayerStage
from loglayer.time_index import TimeRangeIndex
from loglayer.time_parse import parse_datetime, supports_lexicographic


class ContainsLayer(FilterLayer):
    stage = LayerStage.LOGIC
    display_name = "contains"

    def __init__(self, needle, config=None):
        super().__init__(config or {})
        self.needle = needle

    def filter_line(self, content, index=-1):
        return self.needle in content


PATTERN = r"^(\d{4}-\d{2}-\d{2}\s+\d{2}:\d{2}:\d{2})"
FMT = "%Y-%m-%d %H:%M:%S"


def reference_visible(lines, pattern, fmt, start, end):
    """逐行 strptime 的参考实现（变更前的语义）。"""
    compiled = re.compile(pattern)
    start_dt = datetime.strptime(start, fmt) if start else None
    end_dt = datetime.strptime(end, fmt) if end else None
    visible = []
    for index, line in enumerate(lines):
        match = compiled.search(line)
        if not match:
            continue
        try:
            value = datetime.strptime(match.group(1), fmt)
        except ValueError:
            continue
        if start_dt is not None and value < start_dt:
            continue
        if end_dt is not None and value > end_dt:
            continue
        visible.append(index)
    return visible


def sorted_lines():
    return [
        "2024-01-15 10:00:00 INFO start",
        "2024-01-15 10:05:00 INFO second",
        "2024-01-15 10:10:00 WARN third",
        "stack trace without timestamp",
        "2024-01-15 10:20:00 ERROR fourth",
    ]


def unsorted_lines():
    return [
        "2024-01-15 10:10:00 INFO third",
        "2024-01-15 10:00:00 INFO first",
        "stack trace without timestamp",
        "2024-01-15 10:20:00 ERROR fourth",
        "2024-01-15 10:05:00 WARN second",
    ]


class ListReader:
    """最小 LineReader 协议实现，供索引单测使用。"""

    def __init__(self, lines):
        self.lines = lines
        self.line_count = len(lines)

    def read_line(self, index):
        return self.lines[index]


def test_reference_sorted_unsorted_and_missing():
    assert reference_visible(
        sorted_lines(), PATTERN, FMT, "2024-01-15 10:04:00", "2024-01-15 10:11:00"
    ) == [1, 2]
    assert reference_visible(
        unsorted_lines(), PATTERN, FMT, "2024-01-15 10:04:00", "2024-01-15 10:11:00"
    ) == [0, 4]
    for lines in (sorted_lines(), unsorted_lines()):
        visible = reference_visible(
            lines, PATTERN, FMT, "2024-01-15 10:04:00", "2024-01-15 10:11:00"
        )
        # 重复计算结果稳定
        assert visible == reference_visible(
            lines, PATTERN, FMT, "2024-01-15 10:04:00", "2024-01-15 10:11:00"
        )


def test_time_layer_matches_reference():
    layer = TimeLayer(
        {
            "pattern": PATTERN,
            "format": FMT,
            "start": "2024-01-15 10:04:00",
            "end": "2024-01-15 10:11:00",
        }
    )
    for lines in (sorted_lines(), unsorted_lines()):
        expected = reference_visible(
            lines, PATTERN, FMT, "2024-01-15 10:04:00", "2024-01-15 10:11:00"
        )
        actual = [i for i, line in enumerate(lines) if layer.filter_line(line, i)]
        assert actual == expected


def test_time_range_filter_config_binding_is_honoured():
    layer = TimeRangeFilterLayer(
        {
            "start_time": "2024-01-01T00:00:00",
            "end_time": "2024-01-01T23:59:59",
            "time_format": "iso",
            "exclude_outside_range": True,
        }
    )
    assert layer.filter_line("2024-01-01 12:00:00 INFO inside")
    assert not layer.filter_line("2024-01-02 12:00:00 INFO outside")


def test_parse_datetime_iso_parity():
    cases = [
        ("2024-01-15 10:30:45", "%Y-%m-%d %H:%M:%S"),
        ("2024-01-15T10:30:45", "%Y-%m-%dT%H:%M:%S"),
        ("2024-01-15 10:30:45.123", "%Y-%m-%d %H:%M:%S.%f"),
        ("2024-01-15 10:30:45,123", "%Y-%m-%d %H:%M:%S,%f"),
        ("01/15/2024 10:30:45", "%m/%d/%Y %H:%M:%S"),
        ("10:30:45", "%H:%M:%S"),
    ]
    for text, fmt in cases:
        assert parse_datetime(text, fmt) == datetime.strptime(text, fmt)


def test_line_reader_boundaries():
    payload = b"first\n\nsecond-without-newline"
    offsets = array.array("Q", [0])
    for index, byte in enumerate(payload):
        if byte == ord("\n"):
            offsets.append(index + 1)
    reader = LineReader(
        offsets, len(payload), read_bytes=lambda s, e, limit: payload[s:e]
    )
    assert reader.line_count == 3
    assert reader.read_line(0) == "first"
    assert reader.read_line(1) == ""
    assert reader.read_line(2) == "second-without-newline"


@pytest.mark.parametrize(
    "lines",
    [sorted_lines(), unsorted_lines()],
)
def test_time_index_query_matches_reference(lines):
    from loglayer.time_parse import TimeRangeMatcher

    reader = ListReader(lines)
    matcher = TimeRangeMatcher(FMT, "2024-01-15 10:04:00", "2024-01-15 10:11:00")
    index = TimeRangeIndex.build(reader, re.compile(PATTERN), matcher)
    result = index.query(reader, re.compile(PATTERN), matcher)
    expected = reference_visible(
        lines, PATTERN, FMT, "2024-01-15 10:04:00", "2024-01-15 10:11:00"
    )
    assert list(result) == expected


def test_index_cache_key_includes_pattern(monkeypatch):
    lines = sorted_lines() * 10
    reader = ListReader(lines)
    cache = {}
    builds = []
    original_build = TimeRangeIndex.build.__func__

    def counting_build(cls, *args, **kwargs):
        builds.append(1)
        return original_build(cls, *args, **kwargs)

    monkeypatch.setattr(TimeRangeIndex, "build", classmethod(counting_build))
    first = TimeLayer(
        {
            "pattern": PATTERN,
            "format": FMT,
            "start": "2024-01-15 10:04:00",
            "end": "2024-01-15 10:11:00",
        }
    )
    second = TimeLayer(
        {
            "pattern": r"^(\d{4}-\d{2}-\d{2} \d{2}:\d{2}:\d{2})",
            "format": FMT,
            "start": "2024-01-15 10:04:00",
            "end": "2024-01-15 10:11:00",
        }
    )
    assert first.build_prefilter(reader, cache=cache) is not None
    assert second.build_prefilter(reader, cache=cache) is not None
    assert len(builds) == 2, "pattern/format 变化应重建索引"


def test_index_reused_across_ranges(monkeypatch):
    lines = sorted_lines() * 10
    reader = ListReader(lines)
    pattern = re.compile(PATTERN)
    cache = {}
    build_calls = []
    original_build = TimeRangeIndex.build.__func__

    def counting_build(cls, *args, **kwargs):
        build_calls.append(1)
        return original_build(cls, *args, **kwargs)

    monkeypatch.setattr(TimeRangeIndex, "build", classmethod(counting_build))
    first = TimeLayer(
        {
            "pattern": PATTERN,
            "format": FMT,
            "start": "2024-01-15 10:04:00",
            "end": "2024-01-15 10:11:00",
        }
    )
    second = TimeLayer(
        {
            "pattern": PATTERN,
            "format": FMT,
            "start": "2024-01-15 10:06:00",
            "end": "2024-01-15 10:21:00",
        }
    )
    first_result = first.build_prefilter(reader, cache=cache)
    second_result = second.build_prefilter(reader, cache=cache)
    assert first_result is not None and second_result is not None
    assert len(build_calls) == 1
    assert list(first_result.indices) == reference_visible(
        lines, PATTERN, FMT, "2024-01-15 10:04:00", "2024-01-15 10:11:00"
    )
    assert list(second_result.indices) == reference_visible(
        lines, PATTERN, FMT, "2024-01-15 10:06:00", "2024-01-15 10:21:00"
    )


def _run_pipeline(rg_path, path, layers, reader, cache, search_config=None):
    worker = PipelineWorker(
        rg_path,
        str(path),
        layers,
        search_config=search_config,
        line_reader=reader,
        time_index_cache=cache,
    )
    done = threading.Event()
    results = {}

    def on_finished(visible, matches):
        results["visible"] = list(visible) if visible is not None else None
        results["matches"] = matches
        done.set()

    def on_error(message):
        results["error"] = message
        done.set()

    worker.finished.connect(on_finished)
    worker.error.connect(on_error)
    worker.start()
    assert done.wait(timeout=15), results
    assert "error" not in results, results
    return results


def _mmap_reader(tmp_path, lines, name="mmap.log"):
    path = tmp_path / name
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")
    data = path.read_bytes()
    offsets = array.array("Q", [0])
    for index, byte in enumerate(data):
        if byte == ord("\n"):
            offsets.append(index + 1)
    if offsets and offsets[-1] >= len(data):
        offsets.pop()
    handle = path.open("rb")
    mapping = mmap.mmap(handle.fileno(), 0, access=mmap.ACCESS_READ)
    reader = LineReader(offsets, len(data), mmap_obj=mapping)
    return reader, handle, mapping


@pytest.mark.parametrize("lines", [sorted_lines(), unsorted_lines()])
def test_time_index_mmap_prefix_path_matches_reference(tmp_path, lines):
    reader, handle, mapping = _mmap_reader(tmp_path, lines)
    try:
        from loglayer.time_parse import TimeRangeMatcher

        pattern = re.compile(PATTERN)
        matcher = TimeRangeMatcher(
            FMT, "2024-01-15 10:04:00", "2024-01-15 10:11:00"
        )
        index = TimeRangeIndex.build(reader, pattern, matcher)
        result = index.query(reader, pattern, matcher)
        assert list(result) == reference_visible(
            lines, PATTERN, FMT, "2024-01-15 10:04:00", "2024-01-15 10:11:00"
        )
    finally:
        mapping.close()
        handle.close()


def test_time_index_supports_include_missing(tmp_path):
    lines = sorted_lines() + ["2024-99-99 10:05:00 broken"]
    reader = ListReader(lines)
    from loglayer.time_parse import TimeRangeMatcher

    pattern = re.compile(PATTERN)
    matcher = TimeRangeMatcher(
        FMT, "2024-01-15 10:04:00", "2024-01-15 10:11:00"
    )
    index = TimeRangeIndex.build(reader, pattern, matcher)
    result = index.query(reader, pattern, matcher, include_missing=True)
    # 缺失/无法解析的行在 include_missing 时保留
    assert list(result) == [1, 2, 3, 5]


def test_time_range_filter_auto_formats_and_missing():
    in_range = TimeRangeFilterLayer(
        {
            "start_time": "2020-01-01T00:00:00",
            "end_time": "2030-01-01T00:00:00",
            "time_format": "auto",
            "exclude_outside_range": True,
        }
    )
    lines = [
        "2024-01-15 10:30:45.123 INFO standard-ms",
        "2024-01-15T10:30:45.123Z INFO iso-z",
        "2024-01-15 10:30:45,123 INFO log4j",
        "01/15/2024 10:30:45 INFO us",
        "10:30:45 INFO time-only",
        "1705312245 INFO unix",
        "no timestamp",
    ]
    for line in lines[:4] + [lines[5]]:
        assert in_range.filter_line(line), line
    # 仅时间格式解析为 1900 年，落在 2020-2030 范围外
    assert not in_range.filter_line(lines[4])
    assert not in_range.filter_line(lines[-1])

    include_missing = TimeRangeFilterLayer(
        {
            "start_time": "2020-01-01T00:00:00",
            "end_time": "2030-01-01T00:00:00",
            "exclude_outside_range": False,
        }
    )
    assert include_missing.filter_line(lines[-1])


def test_relative_time_layer_precompiled_and_fast_parsed():
    from loglayer.builtin.time_range import RelativeTimeFilterLayer

    layer = RelativeTimeFilterLayer({"unit": "days", "value": "36500"})
    layer.cutoff_time = datetime(2024, 1, 1)
    assert layer.filter_line("2024-01-15 10:30:45 INFO newer")
    assert not layer.filter_line("2023-01-15 10:30:45 INFO older")
    assert not layer.filter_line("no timestamp")


def test_pipeline_time_only_honours_disable_switch(
    bridge_instance, tmp_path, monkeypatch
):
    lines = sorted_lines()
    reader, handle, mapping = _mmap_reader(tmp_path, lines)
    layer = TimeLayer(
        {
            "pattern": PATTERN,
            "format": FMT,
            "start": "2024-01-15 10:04:00",
            "end": "2024-01-15 10:11:00",
        }
    )
    calls = []
    original_filter = TimeLayer.filter_line

    def tracking_filter(self, content, index=-1):
        calls.append(index)
        return original_filter(self, content, index)

    monkeypatch.setenv("LOGLAYER_DISABLE_TIME_INDEX", "1")
    monkeypatch.setattr(TimeLayer, "filter_line", tracking_filter)
    try:
        results = _run_pipeline(
            bridge_instance._get_rg_path(),
            tmp_path / "mmap.log",
            [layer],
            reader,
            {},
        )
    finally:
        mapping.close()
        handle.close()
    assert results["visible"] == reference_visible(
        lines, PATTERN, FMT, "2024-01-15 10:04:00", "2024-01-15 10:11:00"
    )
    assert calls, "降级路径应逐行调用 filter_line"


def test_pipeline_time_only_skips_per_line_filter(bridge_instance, tmp_path, monkeypatch):
    lines = sorted_lines()
    path = tmp_path / "time.log"
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")
    data = path.read_bytes()
    offsets = array.array("Q", [0])
    for index, byte in enumerate(data):
        if byte == ord("\n"):
            offsets.append(index + 1)
    if offsets and offsets[-1] >= len(data):
        offsets.pop()
    reader = LineReader(offsets, len(data), read_bytes=lambda s, e, limit: data[s:e])
    layer = TimeLayer(
        {
            "pattern": PATTERN,
            "format": FMT,
            "start": "2024-01-15 10:04:00",
            "end": "2024-01-15 10:11:00",
        }
    )
    calls = []
    original_filter = TimeLayer.filter_line

    def tracking_filter(self, content, index=-1):
        calls.append(index)
        return original_filter(self, content, index)

    monkeypatch.setattr(TimeLayer, "filter_line", tracking_filter)
    results = _run_pipeline(
        bridge_instance._get_rg_path(), path, [layer], reader, {}
    )
    expected = reference_visible(
        lines, PATTERN, FMT, "2024-01-15 10:04:00", "2024-01-15 10:11:00"
    )
    assert results["visible"] == expected
    assert calls == [], f"时间层不应逐行回调，实际调用 {len(calls)} 次"


class CountingLineReader(LineReader):
    def __init__(self, *args, **kwargs):
        super().__init__(*args, **kwargs)
        self.read_line_calls = 0

    def read_line(self, index):
        self.read_line_calls += 1
        return super().read_line(index)


def test_time_filter_ci_guard_reuses_index_and_prunes(
    bridge_instance, tmp_path, monkeypatch
):
    """CI 守卫：小 fixture 上索引只建一次、窄范围不读全量行、结果 parity。"""
    from datetime import timedelta

    base = datetime(2024, 1, 1)
    lines = [
        f"{(base + timedelta(seconds=i)):%Y-%m-%d %H:%M:%S} INFO line {i}"
        for i in range(20_000)
    ]
    path = tmp_path / "guard.log"
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")
    data = path.read_bytes()
    offsets = array.array("Q", [0])
    for index, byte in enumerate(data):
        if byte == ord("\n"):
            offsets.append(index + 1)
    if offsets and offsets[-1] >= len(data):
        offsets.pop()
    handle = path.open("rb")
    mapping = mmap.mmap(handle.fileno(), 0, access=mmap.ACCESS_READ)
    reader = CountingLineReader(offsets, len(data), mmap_obj=mapping)
    rg = bridge_instance._get_rg_path()
    cache = {}
    builds = []
    original_build = TimeRangeIndex.build.__func__

    def counting_build(cls, *args, **kwargs):
        builds.append(1)
        return original_build(cls, *args, **kwargs)

    monkeypatch.setattr(TimeRangeIndex, "build", classmethod(counting_build))

    def make_layer(start, end):
        return TimeLayer(
            {
                "pattern": PATTERN,
                "format": FMT,
                "start": f"{base + timedelta(seconds=start):{FMT}}",
                "end": f"{base + timedelta(seconds=end):{FMT}}",
            }
        )

    try:
        first = _run_pipeline(
            rg, path, [make_layer(1000, 1100)], reader, cache
        )
        assert len(builds) == 1
        assert first["visible"] == list(range(1000, 1101))

        reader.read_line_calls = 0
        started = time.perf_counter()
        second = _run_pipeline(
            rg, path, [make_layer(5000, 5100)], reader, cache
        )
        elapsed = time.perf_counter() - started
        assert len(builds) == 1, "不同 start/end 应复用同一时间索引"
        assert second["visible"] == list(range(5000, 5101))
        assert reader.read_line_calls < 10_000, (
            "窄范围查询不应读取全量行，实际 "
            f"{reader.read_line_calls}"
        )
        assert elapsed < 2.0, f"小 fixture 窄范围查询超时: {elapsed:.3f}s"
    finally:
        mapping.close()
        handle.close()


def test_pipeline_time_combines_with_native_logic_and_search(
    bridge_instance, tmp_path
):
    lines = [
        "2024-01-15 10:05:00 ERROR in-range match",
        "2024-01-15 10:06:00 INFO in-range match",
        "2024-01-15 10:30:00 ERROR out-of-range match",
        "2024-01-15 10:07:00 ERROR in-range match",
    ]
    reader, handle, mapping = _mmap_reader(tmp_path, lines, name="combo.log")
    path = tmp_path / "combo.log"
    rg = bridge_instance._get_rg_path()
    try:
        time_layer = TimeLayer(
            {
                "pattern": PATTERN,
                "format": FMT,
                "start": "2024-01-15 10:04:00",
                "end": "2024-01-15 10:11:00",
            }
        )
        native = NativeTextFilter(
            {"query": "ERROR", "regex": False, "caseSensitive": True}
        )
        logic = ContainsLayer("in-range")
        results = _run_pipeline(rg, path, [time_layer, native, logic], reader, {})
        assert results["visible"] == [0, 3]

        # 时间层在自定义 logic 之后：前面的 logic 看到全部行，时间层负责求交
        results = _run_pipeline(rg, path, [logic, time_layer], reader, {})
        assert results["visible"] == [0, 1, 3]

        # 搜索匹配仍以物理行号表示，与时间过滤解耦
        results = _run_pipeline(
            rg,
            path,
            [time_layer],
            reader,
            {},
            search_config={
                "query": "ERROR",
                "regex": False,
                "caseSensitive": True,
                "wholeWord": False,
            },
        )
        # 可见集只由图层过滤决定；搜索匹配独立返回物理行号
        assert results["visible"] == [0, 1, 3]
        assert [int(i) for i in results["matches"]] == [0, 2, 3]
    finally:
        mapping.close()
        handle.close()

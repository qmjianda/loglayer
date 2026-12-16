"""相对时间过滤 anchor（当前时间 / 最新日志时间）验收测试。"""

from __future__ import annotations

import array
import mmap
from datetime import datetime

from loglayer.builtin.time_range import RelativeTimeFilterLayer
from loglayer.bridge import PipelineWorker
from loglayer.bridge.line_reader import LineReader


class ListReader:
    """最小 line reader，支持可变的行数与读取计数。"""

    def __init__(self, lines):
        self.lines = lines
        self.read_count = 0

    @property
    def line_count(self):
        return len(self.lines)

    def read_line(self, index):
        self.read_count += 1
        return self.lines[index]


def _mmap_reader(tmp_path, lines):
    path = tmp_path / "relative.log"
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
    return path, LineReader(offsets, len(data), mmap_obj=mapping), handle, mapping


def test_latest_anchor_uses_max_timestamp_not_last_line():
    lines = [
        "2024-06-01T10:00:00Z INFO latest-on-first-line",
        "2024-06-01T09:30:00Z INFO within",
        "2024-06-01T08:59:59Z INFO too-old",
        "2024-06-01T09:00:00Z INFO boundary",
        "no timestamp",
    ]
    layer = RelativeTimeFilterLayer({"unit": "hours", "value": "1", "anchor": "latest"})
    layer.prepare_reader(ListReader(lines))

    assert layer.cutoff_time == datetime(2024, 6, 1, 9, 0, 0)
    assert layer.filter_line(lines[0], 0) is True
    assert layer.filter_line(lines[1], 1) is True
    assert layer.filter_line(lines[2], 2) is False
    assert layer.filter_line(lines[3], 3) is True
    assert layer.filter_line(lines[4], 4) is False


def test_latest_anchor_pipeline_filters_historical_log(tmp_path, bridge_instance):
    lines = [
        "2024-01-01T12:00:00Z INFO latest",
        "2024-01-01T11:30:00Z INFO within",
        "2024-01-01T10:00:00Z INFO old",
        "no timestamp",
        "2024-01-01T11:00:00Z INFO boundary",
    ]
    path, reader, handle, mapping = _mmap_reader(tmp_path, lines)
    layer = RelativeTimeFilterLayer({"unit": "hours", "value": "1", "anchor": "latest"})
    try:
        visible, _ = PipelineWorker(
            bridge_instance._get_rg_path(),
            str(path),
            [layer],
            line_reader=reader,
            time_index_cache={},
        ).run_sync()
    finally:
        mapping.close()
        handle.close()

    assert list(visible) == [0, 1, 4]


def test_latest_anchor_without_timestamps_is_noop():
    layer = RelativeTimeFilterLayer({"unit": "hours", "value": "1", "anchor": "latest"})
    layer.prepare_reader(ListReader(["alpha", "beta"]))
    assert layer.cutoff_time is None
    assert layer.filter_line("alpha", 0) is True
    assert layer.filter_line("beta", 1) is True


def test_invalid_anchor_is_noop_even_with_reader():
    lines = ["2020-01-01T00:00:00Z INFO old", "2024-01-01T00:00:00Z INFO new"]
    layer = RelativeTimeFilterLayer({"unit": "hours", "value": "1", "anchor": "weeks"})
    layer.prepare_reader(ListReader(lines))
    assert layer.cutoff_time is None
    for index, line in enumerate(lines):
        assert layer.filter_line(line, index) is True


def test_latest_anchor_exclude_older_false_keeps_everything():
    lines = ["2020-01-01T00:00:00Z INFO old", "no timestamp"]
    layer = RelativeTimeFilterLayer(
        {"unit": "hours", "value": "1", "anchor": "latest", "exclude_older": False}
    )
    layer.prepare_reader(ListReader(lines))
    for index, line in enumerate(lines):
        assert layer.filter_line(line, index) is True


def test_latest_anchor_cache_reuses_and_extends_on_append():
    lines = [
        "2024-01-01T01:00:00Z INFO first",
        "2024-01-01T02:00:00Z INFO second",
    ]
    reader = ListReader(lines)
    cache = {}
    layer = RelativeTimeFilterLayer({"unit": "hours", "value": "1", "anchor": "latest"})
    layer.prepare_reader(reader, cache=cache)
    assert reader.read_count == 2
    assert layer.cutoff_time == datetime(2024, 1, 1, 1, 0, 0)

    # 同快照重复 prepare 应直接命中缓存，不再读行
    layer.reset()
    layer.prepare_reader(reader, cache=cache)
    assert reader.read_count == 2
    assert layer.cutoff_time == datetime(2024, 1, 1, 1, 0, 0)

    # 追加一行更晚日志：只扫描新增行并推进 cutoff
    lines.append("2024-01-01T05:00:00Z INFO appended")
    layer.reset()
    layer.prepare_reader(reader, cache=cache)
    assert reader.read_count == 3
    assert layer.cutoff_time == datetime(2024, 1, 1, 4, 0, 0)
    assert layer.filter_line("2024-01-01T04:30:00Z INFO keep", 0) is True
    assert layer.filter_line("2024-01-01T03:30:00Z INFO drop", 0) is False

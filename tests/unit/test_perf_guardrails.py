"""确定性性能护栏：watch 增量读取范围与时间索引复用。"""

import os
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "..", "backend"))

from loglayer.bridge.bounded_input import BoundedInput
from loglayer.bridge.utils import get_creationflags
from loglayer.builtin.time import TimeLayer
from loglayer.time_index import TimeRangeIndex

PATTERN = r"^(\d{4}-\d{2}-\d{2}\s+\d{2}:\d{2}:\d{2})"
FMT = "%Y-%m-%d %H:%M:%S"
REPO_ROOT = Path(__file__).resolve().parents[2]


class CountingHandle:
    """记录每次 read 的区间，用于证明没有回读历史。"""

    def __init__(self, data: bytes):
        self.data = data
        self.pos = 0
        self.reads = []

    def seek(self, pos: int) -> None:
        self.pos = pos

    def read(self, size: int) -> bytes:
        chunk = self.data[self.pos : self.pos + size]
        self.reads.append((self.pos, self.pos + len(chunk)))
        self.pos += len(chunk)
        return chunk


class CountingReader:
    """LineReader 协议实现，统计 read_line 次数。"""

    def __init__(self, lines):
        self.lines = lines
        self.line_count = len(lines)
        self.reads = 0

    def read_line(self, index: int) -> str:
        self.reads += 1
        return self.lines[index]


def test_bounded_input_reads_only_requested_range():
    handle = CountingHandle(b"0123456789")
    bounded = BoundedInput(handle, end=9, start=3)
    process = bounded.start(
        [
            sys.executable,
            "-c",
            "import sys; sys.stdout.buffer.write(sys.stdin.buffer.read())",
        ],
        stdout=subprocess.PIPE,
        creationflags=get_creationflags(),
    )
    try:
        output = process.stdout.read()
        process.wait(timeout=5)
    finally:
        if process.poll() is None:
            process.kill()
        bounded.finish()

    assert output == b"345678"
    assert handle.reads
    assert all(start >= 3 and end <= 9 for start, end in handle.reads)
    assert not any(start < 3 for start, _end in handle.reads)


def test_time_index_second_query_reuses_cache(monkeypatch):
    lines = [
        f"2024-01-15 10:{i // 60:02d}:{i % 60:02d} INFO line {i}"
        for i in range(3000)
    ]
    reader = CountingReader(lines)
    cache = {}

    first = TimeLayer(
        {
            "pattern": PATTERN,
            "format": FMT,
            "start": "2024-01-15 10:00:00",
            "end": "2024-01-15 10:10:00",
        }
    )
    second = TimeLayer(
        {
            "pattern": PATTERN,
            "format": FMT,
            "start": "2024-01-15 10:05:00",
            "end": "2024-01-15 10:15:00",
        }
    )

    first_result = first.build_prefilter(reader, cache=cache)
    assert first_result is not None
    reads_after_first = reader.reads
    assert reads_after_first >= len(lines)

    builds = []
    original_build = TimeRangeIndex.build.__func__

    def counting_build(cls, *args, **kwargs):
        builds.append(1)
        return original_build(cls, *args, **kwargs)

    monkeypatch.setattr(TimeRangeIndex, "build", classmethod(counting_build))
    second_result = second.build_prefilter(reader, cache=cache)

    assert second_result is not None
    assert builds == [], "第二次查询不应重建时间索引"
    extra_reads = reader.reads - reads_after_first
    assert 0 < extra_reads <= 1024, (
        f"第二次查询只应扫描候选块（≤1024 行），实际新增 {extra_reads} 行读取"
    )
    assert list(first_result.indices)[:1] == [0]
    assert list(first_result.indices)[-1:] == [600]
    assert list(second_result.indices)[:1] == [300]
    assert list(second_result.indices)[-1:] == [900]


def test_ci_runs_perf_guard_before_backend_tests():
    ci = (REPO_ROOT / ".github" / "workflows" / "ci.yml").read_text(encoding="utf-8")
    guard = "tests/unit/test_perf_guardrails.py"
    assert guard in ci
    assert ci.index(guard) < ci.index("Run backend tests")

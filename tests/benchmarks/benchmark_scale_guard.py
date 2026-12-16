#!/usr/bin/env python3
"""中等规模（默认 200MB / CI 128MB）性能与内存护栏。

生成确定性日志（每 10 行一条 ERROR、时间戳按 60 秒循环），测量：
- 行偏移索引（scan_line_offsets）
- 正则搜索（ERROR 匹配计数）
- 时间索引构建与查询（TimeRangeIndex）
- 进程峰值 RSS

预算用于捕获数量级回退而非精确性能断言；1.3GB 大文件由独立 heavy e2e workflow 覆盖。
"""

from __future__ import annotations

import argparse
import json
import mmap
import re
import sys
import time
from dataclasses import dataclass
from pathlib import Path
from tempfile import TemporaryDirectory
from typing import Final

BENCHMARK_DIRECTORY: Final = Path(__file__).resolve().parent
if str(BENCHMARK_DIRECTORY) not in sys.path:
    sys.path.insert(0, str(BENCHMARK_DIRECTORY))

BACKEND_DIRECTORY: Final = BENCHMARK_DIRECTORY.parents[1] / "backend"
if str(BACKEND_DIRECTORY) not in sys.path:
    sys.path.insert(0, str(BACKEND_DIRECTORY))

from loglayer.bridge.line_reader import LineReader
from loglayer.encoding import scan_line_offsets
from loglayer.time_index import TimeRangeIndex
from loglayer.time_parse import TimeRangeMatcher

DEFAULT_SIZE_MB: Final = 200.0
TIME_PATTERN: Final = re.compile(r"^(\d{4}-\d{2}-\d{2} \d{2}:\d{2}:\d{2})")
TIME_FORMAT: Final = "%Y-%m-%d %H:%M:%S"


def _line(index: int) -> str:
    level = "ERROR" if index % 10 == 0 else "INFO"
    return (
        f"2024-01-01 00:00:{index % 60:02d} [{level}] "
        f"scale guard line index={index} payload=0123456789abcdef\n"
    )


@dataclass(frozen=True, slots=True)
class ScaleThresholds:
    index_duration_seconds: float = 5.0
    search_duration_seconds: float = 5.0
    time_index_build_seconds: float = 15.0
    time_query_duration_seconds: float = 15.0
    peak_rss_mb: float = 512.0


@dataclass(frozen=True, slots=True)
class ScaleResult:
    fixture_size_mb: float
    fixture_size_bytes: int
    line_count: int
    match_count: int
    time_query_matches: int
    index_duration_seconds: float
    search_duration_seconds: float
    time_index_build_seconds: float
    time_query_duration_seconds: float
    peak_rss_mb: float | None


class ScaleResultError(ValueError):
    """规模基准结果不符合预期时抛出。"""


DEFAULT_THRESHOLDS: Final = ScaleThresholds()


def generate_scale_fixture(path: Path, size_mb: float = DEFAULT_SIZE_MB) -> tuple[int, int]:
    """生成确定性规模 fixture，返回 (line_count, actual_size_bytes)。"""
    target = max(1, int(size_mb * 1024 * 1024))
    written = 0
    index = 0
    with path.open("wb") as fixture:
        while written < target:
            chunk: list[str] = []
            for _ in range(2048):
                line = _line(index)
                chunk.append(line)
                written += len(line)
                index += 1
            fixture.write("".join(chunk).encode("utf-8"))
    return index, written


def read_peak_rss_mb() -> float | None:
    """读取当前进程峰值 RSS（Linux VmHWM / Unix ru_maxrss）。"""
    try:
        status = Path("/proc/self/status").read_text(encoding="utf-8")
        for line in status.splitlines():
            if line.startswith("VmHWM:"):
                return int(line.split()[1]) / 1024.0
    except OSError:
        pass
    try:
        import resource

        value = float(resource.getrusage(resource.RUSAGE_SELF).ru_maxrss)
        if sys.platform == "darwin":
            return value / (1024.0 * 1024.0)
        return value / 1024.0
    except (ImportError, OSError, ValueError):
        return None


def _expected_time_matches(line_count: int) -> int:
    full, remainder = divmod(line_count, 60)
    return full * 11 + max(0, min(remainder, 21) - 10)


def run_scale_benchmark(size_mb: float = DEFAULT_SIZE_MB) -> ScaleResult:
    """生成 fixture 并执行全部规模测量。"""
    with TemporaryDirectory(prefix="loglayer-scale-") as directory:
        path = Path(directory) / "scale.log"
        line_count, size = generate_scale_fixture(path, size_mb)
        with path.open("rb") as stream:
            with mmap.mmap(stream.fileno(), 0, access=mmap.ACCESS_READ) as mapped:
                started = time.perf_counter()
                offsets = scan_line_offsets(mapped, size, "utf-8")
                index_duration = time.perf_counter() - started
                if len(offsets) != line_count:
                    raise ScaleResultError(
                        f"index line count mismatch: {len(offsets)} != {line_count}"
                    )

                started = time.perf_counter()
                match_count = sum(1 for _ in re.finditer(b"ERROR", mapped))
                search_duration = time.perf_counter() - started
                expected_matches = (line_count + 9) // 10
                if match_count != expected_matches:
                    raise ScaleResultError(
                        f"search match count mismatch: {match_count} != {expected_matches}"
                    )

                reader = LineReader(offsets, size, mmap_obj=mapped, encoding="utf-8")
                matcher = TimeRangeMatcher(
                    TIME_FORMAT,
                    "2024-01-01 00:00:10",
                    "2024-01-01 00:00:20",
                )
                started = time.perf_counter()
                time_index = TimeRangeIndex.build(reader, TIME_PATTERN, matcher)
                time_build_duration = time.perf_counter() - started
                if time_index is None:
                    raise ScaleResultError("time index build returned None")

                started = time.perf_counter()
                result_indices = time_index.query(reader, TIME_PATTERN, matcher)
                time_query_duration = time.perf_counter() - started
                if result_indices is None:
                    raise ScaleResultError("time index query returned None")
                time_query_matches = len(result_indices)
                expected_time = _expected_time_matches(line_count)
                if time_query_matches != expected_time:
                    raise ScaleResultError(
                        f"time query match count mismatch: {time_query_matches} != {expected_time}"
                    )

        return ScaleResult(
            fixture_size_mb=round(size / (1024 * 1024), 3),
            fixture_size_bytes=size,
            line_count=line_count,
            match_count=match_count,
            time_query_matches=time_query_matches,
            index_duration_seconds=index_duration,
            search_duration_seconds=search_duration,
            time_index_build_seconds=time_build_duration,
            time_query_duration_seconds=time_query_duration,
            peak_rss_mb=read_peak_rss_mb(),
        )


def evaluate_scale_thresholds(
    result: ScaleResult,
    thresholds: ScaleThresholds = DEFAULT_THRESHOLDS,
) -> tuple[str, ...]:
    """返回所有超过预算的指标消息。"""
    failures: list[str] = []
    duration_checks = (
        ("index_duration_seconds", result.index_duration_seconds, thresholds.index_duration_seconds),
        ("search_duration_seconds", result.search_duration_seconds, thresholds.search_duration_seconds),
        (
            "time_index_build_seconds",
            result.time_index_build_seconds,
            thresholds.time_index_build_seconds,
        ),
        (
            "time_query_duration_seconds",
            result.time_query_duration_seconds,
            thresholds.time_query_duration_seconds,
        ),
    )
    for name, value, budget in duration_checks:
        if value > budget:
            failures.append(f"{name}={value:.6f}s exceeds {budget:.6f}s")
    if (
        result.peak_rss_mb is not None
        and result.peak_rss_mb > thresholds.peak_rss_mb
    ):
        failures.append(
            f"peak_rss_mb={result.peak_rss_mb:.6f} exceeds {thresholds.peak_rss_mb:.6f}"
        )
    return tuple(failures)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="中等规模性能/内存护栏")
    parser.add_argument(
        "--size-mb",
        type=float,
        default=DEFAULT_SIZE_MB,
        help=f"fixture 大小（MB，默认 {DEFAULT_SIZE_MB:.0f}；CI 使用 128）",
    )
    args = parser.parse_args(argv)
    if args.size_mb <= 0:
        parser.error("--size-mb 必须为正数")
    try:
        result = run_scale_benchmark(size_mb=args.size_mb)
    except (ScaleResultError, OSError) as error:
        print(json.dumps({"error": str(error)}, ensure_ascii=False), file=sys.stderr)
        return 1
    payload = {
        "fixture_size_mb": result.fixture_size_mb,
        "fixture_size_bytes": result.fixture_size_bytes,
        "line_count": result.line_count,
        "match_count": result.match_count,
        "time_query_matches": result.time_query_matches,
        "index_duration_seconds": result.index_duration_seconds,
        "search_duration_seconds": result.search_duration_seconds,
        "time_index_build_seconds": result.time_index_build_seconds,
        "time_query_duration_seconds": result.time_query_duration_seconds,
        "peak_rss_mb": result.peak_rss_mb,
    }
    print(json.dumps(payload, ensure_ascii=False, sort_keys=True))
    failures = evaluate_scale_thresholds(result)
    if failures:
        print("scale benchmark regression: " + "; ".join(failures), file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

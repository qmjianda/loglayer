#!/usr/bin/env -S uv run --script
# /// script
# requires-python = ">=3.10"
# dependencies = []
# ///

# ─── How to run ───
# 1. Install uv (if not installed):
#      curl -LsSf https://astral.sh/uv/install.sh | sh
# 2. Run directly (no venv or service required):
#      uv run tests/benchmarks/benchmark_guard.py
# ──────────────────

"""Run the small CI performance guard against a deterministic local fixture.

The 1.0-second indexing, 0.5-second search, 0.5-second encoded-index and
2.0-second 100k-line JSON-filter budgets are conservative round numbers. On the
local Linux baseline measured with this command on 2026-12-15, the fixtures
measured 0.004-0.17 seconds each. The guard is designed to catch
order-of-magnitude regressions while tolerating CI variance; it is not a source
of README performance claims.
"""

from __future__ import annotations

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

from benchmark_indexing import fast_indexing
from loglayer.builtin.json_field import JsonFieldLayer
from loglayer.encoding import scan_line_offsets


FIXTURE_LINE_COUNT: Final = 50_000
JSON_FIXTURE_LINE_COUNT: Final = 100_000
JsonScalar = int | float | str | bool | None


@dataclass(frozen=True, slots=True)
class BenchmarkThresholds:
    index_duration_seconds: float
    search_duration_seconds: float
    encoded_index_duration_seconds: float
    json_filter_duration_seconds: float


@dataclass(frozen=True, slots=True)
class BenchmarkResult:
    fixture_size_bytes: int
    line_count: int
    index_duration_seconds: float
    search_duration_seconds: float
    encoded_index_duration_seconds: float
    json_filter_duration_seconds: float


class BenchmarkResultError(ValueError):
    """Raised when benchmark JSON does not match the guard contract."""


DEFAULT_THRESHOLDS: Final = BenchmarkThresholds(
    index_duration_seconds=1.0,
    search_duration_seconds=0.5,
    encoded_index_duration_seconds=0.5,
    json_filter_duration_seconds=2.0,
)


def _positive_number(payload: dict[str, JsonScalar], key: str) -> float:
    value = payload.get(key)
    if isinstance(value, bool) or not isinstance(value, (int, float)) or value <= 0:
        raise BenchmarkResultError(f"{key} must be a positive number")
    return float(value)


def parse_result(raw_json: str) -> BenchmarkResult:
    """Parse and validate the machine-readable benchmark result."""
    try:
        payload = json.loads(raw_json)
    except json.JSONDecodeError as error:
        raise BenchmarkResultError("benchmark output is not valid JSON") from error

    if not isinstance(payload, dict):
        raise BenchmarkResultError("benchmark output must be a JSON object")
    payload_values: dict[str, JsonScalar] = {}
    for key, value in payload.items():
        if not isinstance(key, str) or not isinstance(value, (str, int, float, bool)) and value is not None:
            raise BenchmarkResultError("benchmark output must contain scalar values")
        payload_values[key] = value

    size = payload_values.get("fixture_size_bytes")
    lines = payload_values.get("line_count")
    if isinstance(size, bool) or not isinstance(size, int) or size <= 0:
        raise BenchmarkResultError("fixture_size_bytes must be a positive integer")
    if isinstance(lines, bool) or not isinstance(lines, int) or lines <= 0:
        raise BenchmarkResultError("line_count must be a positive integer")

    return BenchmarkResult(
        fixture_size_bytes=size,
        line_count=lines,
        index_duration_seconds=_positive_number(payload_values, "index_duration_seconds"),
        search_duration_seconds=_positive_number(payload_values, "search_duration_seconds"),
        encoded_index_duration_seconds=_positive_number(
            payload_values, "encoded_index_duration_seconds"
        ),
        json_filter_duration_seconds=_positive_number(
            payload_values, "json_filter_duration_seconds"
        ),
    )


def evaluate_thresholds(
    result: BenchmarkResult,
    thresholds: BenchmarkThresholds = DEFAULT_THRESHOLDS,
) -> tuple[str, ...]:
    """Return one message for each duration that exceeds its budget."""
    failures: list[str] = []
    if result.index_duration_seconds > thresholds.index_duration_seconds:
        failures.append(
            "index_duration_seconds="
            f"{result.index_duration_seconds:.6f}s exceeds "
            f"{thresholds.index_duration_seconds:.6f}s"
        )
    if result.search_duration_seconds > thresholds.search_duration_seconds:
        failures.append(
            "search_duration_seconds="
            f"{result.search_duration_seconds:.6f}s exceeds "
            f"{thresholds.search_duration_seconds:.6f}s"
        )
    if (
        result.encoded_index_duration_seconds
        > thresholds.encoded_index_duration_seconds
    ):
        failures.append(
            "encoded_index_duration_seconds="
            f"{result.encoded_index_duration_seconds:.6f}s exceeds "
            f"{thresholds.encoded_index_duration_seconds:.6f}s"
        )
    if result.json_filter_duration_seconds > thresholds.json_filter_duration_seconds:
        failures.append(
            "json_filter_duration_seconds="
            f"{result.json_filter_duration_seconds:.6f}s exceeds "
            f"{thresholds.json_filter_duration_seconds:.6f}s"
        )
    return tuple(failures)


def generate_fixture(path: Path, line_count: int = FIXTURE_LINE_COUNT) -> None:
    """Write a repeatable log fixture with a known number of newline records."""
    with path.open("wb") as fixture:
        for index in range(line_count):
            level = b"ERROR" if index % 10 == 0 else b"INFO"
            fixture.write(f"{index:08d} ".encode() + level + b" deterministic log entry\n")


def generate_encoded_fixture(path: Path, line_count: int = FIXTURE_LINE_COUNT) -> None:
    """Write a GBK fixture with the same line count as the UTF-8 fixture."""
    with path.open("wb") as fixture:
        for index in range(line_count):
            level = "错误" if index % 10 == 0 else "正常"
            fixture.write(f"{index:08d} {level} 编码行扫描测试\n".encode("gbk"))


def generate_json_fixture(path: Path, line_count: int = JSON_FIXTURE_LINE_COUNT) -> None:
    """Write a JSON Lines fixture with a known number of matching ERROR rows."""
    with path.open("w", encoding="utf-8") as fixture:
        for index in range(line_count):
            level = "ERROR" if index % 10 == 0 else "INFO"
            fixture.write(
                json.dumps(
                    {
                        "level": level,
                        "message": "deterministic json log entry",
                        "index": index,
                        "context": {"id": index % 100},
                    },
                    separators=(",", ":"),
                )
                + "\n"
            )


def run_benchmark() -> BenchmarkResult:
    """Generate the fixture, measure indexing and searching, and return results."""
    with TemporaryDirectory(prefix="loglayer-benchmark-") as directory:
        fixture_path = Path(directory) / "fixture.log"
        generate_fixture(fixture_path)
        fixture_size = fixture_path.stat().st_size
        with fixture_path.open("rb") as fixture:
            with mmap.mmap(fixture.fileno(), 0, access=mmap.ACCESS_READ) as mapped:
                indexed_lines, index_duration = fast_indexing(mapped, fixture_size)
                search_start = time.perf_counter()
                match_count = sum(1 for _ in re.finditer(b"ERROR", mapped))
                search_duration = time.perf_counter() - search_start

        expected_matches = (FIXTURE_LINE_COUNT + 9) // 10
        if indexed_lines != FIXTURE_LINE_COUNT or match_count != expected_matches:
            msg = f"fixture measurements invalid: lines={indexed_lines}, matches={match_count}"
            raise BenchmarkResultError(msg)

        encoded_path = Path(directory) / "fixture-gbk.log"
        generate_encoded_fixture(encoded_path)
        encoded_size = encoded_path.stat().st_size
        with encoded_path.open("rb") as encoded_fixture:
            with mmap.mmap(
                encoded_fixture.fileno(), 0, access=mmap.ACCESS_READ
            ) as encoded_mapped:
                encoded_start = time.perf_counter()
                offsets = scan_line_offsets(encoded_mapped, encoded_size, "gbk")
                encoded_index_duration = time.perf_counter() - encoded_start
        if len(offsets) != FIXTURE_LINE_COUNT:
            msg = f"encoded fixture measurements invalid: lines={len(offsets)}"
            raise BenchmarkResultError(msg)

        json_path = Path(directory) / "fixture.jsonl"
        generate_json_fixture(json_path)
        layer = JsonFieldLayer(
            {"field": "level", "operator": "equals", "value": "ERROR"}
        )
        json_start = time.perf_counter()
        matched = 0
        with json_path.open("r", encoding="utf-8") as json_fixture:
            for line in json_fixture:
                if layer.filter_line(line):
                    matched += 1
        json_filter_duration = time.perf_counter() - json_start
        expected_json_matches = (JSON_FIXTURE_LINE_COUNT + 9) // 10
        if matched != expected_json_matches:
            msg = f"json fixture measurements invalid: matches={matched}"
            raise BenchmarkResultError(msg)

        return BenchmarkResult(
            fixture_size_bytes=fixture_size,
            line_count=indexed_lines,
            index_duration_seconds=index_duration,
            search_duration_seconds=search_duration,
            encoded_index_duration_seconds=encoded_index_duration,
            json_filter_duration_seconds=json_filter_duration,
        )


def main() -> int:
    """Print one JSON result and return a regression status code."""
    try:
        result = run_benchmark()
    except (BenchmarkResultError, OSError) as error:
        print(json.dumps({"error": str(error)}), file=sys.stderr)
        return 1

    output = json.dumps(
        {
            "fixture_size_bytes": result.fixture_size_bytes,
            "line_count": result.line_count,
            "index_duration_seconds": result.index_duration_seconds,
            "search_duration_seconds": result.search_duration_seconds,
            "encoded_index_duration_seconds": result.encoded_index_duration_seconds,
            "json_filter_duration_seconds": result.json_filter_duration_seconds,
        },
        sort_keys=True,
    )
    print(output)
    failures = evaluate_thresholds(result)
    if failures:
        print("benchmark regression: " + "; ".join(failures), file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

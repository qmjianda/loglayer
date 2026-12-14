#!/usr/bin/env python3
"""手动编码大文件基准：对比 UTF-8/GBK/UTF-16 行偏移扫描。

不接入 CI（CI 使用 50k 行的确定性预算，见 benchmark_guard.py）。发版前可运行：

    python tests/benchmarks/benchmark_encoding.py --lines 1000000
"""

from __future__ import annotations

import argparse
import json
import mmap
import sys
import time
from pathlib import Path
from tempfile import TemporaryDirectory

BENCHMARK_DIRECTORY = Path(__file__).resolve().parent
BACKEND_DIRECTORY = BENCHMARK_DIRECTORY.parents[1] / "backend"
if str(BACKEND_DIRECTORY) not in sys.path:
    sys.path.insert(0, str(BACKEND_DIRECTORY))

from loglayer.encoding import scan_line_offsets

DEFAULT_ENCODINGS = "utf-8,gbk,utf-16-le"
LINE_TEMPLATE = "2026-12-15 10:00:00 INFO 编码基准测试 中文日志 {index}\n"


def generate_fixture(path: Path, line_count: int, encoding: str) -> None:
    with path.open("wb") as stream:
        for index in range(line_count):
            stream.write(LINE_TEMPLATE.format(index=index).encode(encoding))


def measure_scan(path: Path, encoding: str) -> dict[str, float | int | str]:
    size = path.stat().st_size
    with path.open("rb") as stream:
        with mmap.mmap(stream.fileno(), 0, access=mmap.ACCESS_READ) as mapped:
            started = time.perf_counter()
            offsets = scan_line_offsets(mapped, size, encoding)
            duration = time.perf_counter() - started
    lines = len(offsets)
    return {
        "encoding": encoding,
        "lines": lines,
        "bytes": size,
        "seconds": duration,
        "lines_per_second": lines / duration if duration else 0.0,
    }


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="编码大文件行扫描基准")
    parser.add_argument("--lines", type=int, default=1_000_000, help="每个编码生成的行数")
    parser.add_argument(
        "--encodings",
        default=DEFAULT_ENCODINGS,
        help=f"逗号分隔的编码列表（默认 {DEFAULT_ENCODINGS}）",
    )
    args = parser.parse_args(argv)
    if args.lines <= 0:
        parser.error("--lines 必须为正数")

    encodings = [item.strip() for item in args.encodings.split(",") if item.strip()]
    results: list[dict[str, float | int | str]] = []
    with TemporaryDirectory(prefix="loglayer-encoding-benchmark-") as directory:
        for encoding in encodings:
            path = Path(directory) / f"fixture-{encoding}.log"
            generate_fixture(path, args.lines, encoding)
            result = measure_scan(path, encoding)
            if result["lines"] != args.lines:
                print(
                    f"[Benchmark] {encoding} 行数不符: {result['lines']} != {args.lines}",
                    file=sys.stderr,
                )
                return 1
            results.append(result)

    print(json.dumps(results, ensure_ascii=False, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

#!/usr/bin/env python3
"""端到端时间范围过滤基准。

用法:
  # 小 fixture（默认 20 万行，自动生成到临时目录）
  python3 tests/benchmarks/benchmark_time_filter.py

  # 1.3GB 稠密时间戳 fixture（不存在时生成）
  python3 tests/benchmarks/benchmark_time_filter.py \
      --file tests/logs/time_dense_test.log --generate 22919353

  # 复用已有大文件（例如 tests/logs/large_test.log）
  python3 tests/benchmarks/benchmark_time_filter.py --file tests/logs/large_test.log \
      --start "2026-01-29 20:52:00" --end "2026-01-29 20:52:59"

输出一行 JSON，包含索引/过滤端到端耗时；用于变更前后对比。
"""

from __future__ import annotations

import argparse
import json
import os
import sys
import tempfile
import threading
import time
from datetime import datetime, timedelta
from pathlib import Path

BACKEND = Path(__file__).resolve().parents[2] / "backend"
if str(BACKEND) not in sys.path:
    sys.path.insert(0, str(BACKEND))

from loglayer.bridge import FileBridge  # noqa: E402
from loglayer.builtin.time import TimeLayer  # noqa: E402

PATTERN = r"^(\d{4}-\d{2}-\d{2}\s+\d{2}:\d{2}:\d{2})"
FMT = "%Y-%m-%d %H:%M:%S"
BASE_TIME = datetime(2024, 1, 1, 0, 0, 0)


def install_legacy_strptime() -> None:
    """模拟变更前的逐行 strptime 路径，用于复现基线。"""
    os.environ["LOGLAYER_DISABLE_TIME_INDEX"] = "1"

    def legacy_filter_line(self, content, index=-1):
        if not self.pattern_re:
            return True
        if not self.start_dt and not self.end_dt:
            return True
        match = self.pattern_re.search(content)
        if not match:
            return False
        try:
            value = datetime.strptime(match.group(1), self.format)
            if self.start_dt is not None and value < self.start_dt:
                return False
            if self.end_dt is not None and value > self.end_dt:
                return False
            return True
        except Exception:
            return False

    TimeLayer.filter_line = legacy_filter_line


def generate_dense(path: Path, line_count: int) -> None:
    """生成每行都带递增秒级时间戳的稠密日志。"""
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("wb", buffering=1024 * 1024) as handle:
        for index in range(line_count):
            timestamp = BASE_TIME + timedelta(seconds=index)
            handle.write(
                f"{timestamp:%Y-%m-%d %H:%M:%S} INFO request id={index} payload=ok\n".encode()
            )


def wait_loaded(bridge: FileBridge, file_id: str, timeout: float) -> dict:
    loaded = threading.Event()
    payload: dict = {}

    def on_loaded(fid, info):
        if fid == file_id:
            payload.update(json.loads(info))
            loaded.set()

    bridge.fileLoaded.connect(on_loaded)
    try:
        if not bridge.open_file(file_id, str(active_file[0])):
            raise RuntimeError(f"open_file failed: {active_file[0]}")
        if not loaded.wait(timeout):
            raise TimeoutError("file indexing timed out")
        return payload
    finally:
        bridge.fileLoaded.disconnect(on_loaded)


active_file: list[Path] = [Path()]


def sync_and_time(bridge: FileBridge, file_id: str, start: str, end: str, timeout: float) -> float:
    finished = threading.Event()
    errors: list[str] = []

    def on_finished(fid, *_args):
        if fid == file_id:
            finished.set()

    def on_error(fid, _stage, message):
        if fid == file_id:
            errors.append(message)
            finished.set()

    bridge.pipelineFinished.connect(on_finished)
    bridge.operationError.connect(on_error)
    layer = {
        "id": "time-bench",
        "type": "TIME_RANGE",
        "enabled": True,
        "config": {
            "pattern": PATTERN,
            "format": FMT,
            "start": start,
            "end": end,
        },
    }
    started = time.perf_counter()
    try:
        if not bridge.sync_layers(file_id, json.dumps([layer]), ""):
            raise RuntimeError("sync_layers failed")
        if not finished.wait(timeout):
            raise TimeoutError("time filter pipeline timed out")
        if errors:
            raise RuntimeError("; ".join(errors))
        return time.perf_counter() - started
    finally:
        bridge.pipelineFinished.disconnect(on_finished)
        bridge.operationError.disconnect(on_error)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--file", default="")
    parser.add_argument("--generate", type=int, default=0, help="生成指定行数的稠密 fixture")
    parser.add_argument("--lines", type=int, default=200_000, help="默认小 fixture 行数")
    parser.add_argument("--start", default="")
    parser.add_argument("--end", default="")
    parser.add_argument("--timeout", type=float, default=600.0)
    parser.add_argument(
        "--legacy-strptime",
        action="store_true",
        help="模拟变更前的逐行 strptime 路径以复现基线",
    )
    args = parser.parse_args()

    if args.legacy_strptime:
        install_legacy_strptime()

    temporary = None
    if args.file:
        path = Path(args.file).resolve()
        if args.generate and not path.exists():
            print(f"[benchmark] generating {args.generate} lines at {path}", file=sys.stderr)
            generate_dense(path, args.generate)
    else:
        temporary = tempfile.TemporaryDirectory(prefix="loglayer-time-bench-")
        path = Path(temporary.name) / "dense.log"
        print(f"[benchmark] generating {args.lines} lines at {path}", file=sys.stderr)
        generate_dense(path, args.lines)

    line_count = args.generate or args.lines
    if args.file and path.exists():
        with path.open("rb") as handle:
            line_count = sum(1 for _ in handle)

    if args.start and args.end:
        start, end = args.start, args.end
    else:
        # 默认选择文件中间约 5% 的时间范围；稠密 fixture 每行 +1s。
        start_dt = BASE_TIME + timedelta(seconds=max(0, line_count // 4))
        end_dt = start_dt + timedelta(seconds=max(1, line_count // 20))
        start, end = f"{start_dt:{FMT}}", f"{end_dt:{FMT}}"

    workspace = tempfile.TemporaryDirectory(prefix="loglayer-time-ws-")
    bridge = FileBridge()
    bridge.set_workspace_dir(workspace.name)
    active_file[0] = path
    try:
        info = wait_loaded(bridge, "bench", args.timeout)
        first = sync_and_time(bridge, "bench", start, end, args.timeout)
        second_start = BASE_TIME + timedelta(seconds=max(0, line_count // 3))
        second_end = second_start + timedelta(seconds=max(1, line_count // 10))
        second = sync_and_time(
            bridge,
            "bench",
            f"{second_start:{FMT}}",
            f"{second_end:{FMT}}",
            args.timeout,
        )
        narrow_start = BASE_TIME + timedelta(seconds=max(0, line_count // 2))
        narrow_end = narrow_start + timedelta(seconds=max(1, line_count // 100))
        narrow = sync_and_time(
            bridge,
            "bench",
            f"{narrow_start:{FMT}}",
            f"{narrow_end:{FMT}}",
            args.timeout,
        )
        result = {
            "mode": "legacy_strptime" if args.legacy_strptime else "time_index",
            "file": str(path),
            "size_bytes": path.stat().st_size,
            "line_count": info.get("lineCount", line_count),
            "start": start,
            "end": end,
            "first_filter_seconds": round(first, 3),
            "second_filter_seconds": round(second, 3),
            "narrow_filter_seconds": round(narrow, 3),
        }
        print(json.dumps(result, ensure_ascii=False, sort_keys=True))
        return 0
    finally:
        bridge.close_file("bench")
        workspace.cleanup()
        if temporary is not None:
            temporary.cleanup()


if __name__ == "__main__":
    raise SystemExit(main())

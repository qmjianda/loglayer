#!/usr/bin/env python3
"""生成确定性 1.3GB dense-timestamp 日志 fixture（每行递增 1 秒时间戳）。"""
import os
import sys
import time

DEFAULT_PATH = "/tmp/loglayer_dense_1300.log"
DEFAULT_SIZE_GB = 1.3
START_EPOCH = 1704067200  # 2024-01-01 00:00:00 UTC


def main() -> None:
    path = sys.argv[1] if len(sys.argv) > 1 else DEFAULT_PATH
    size_gb = float(sys.argv[2]) if len(sys.argv) > 2 else DEFAULT_SIZE_GB
    target = int(size_gb * 1024 * 1024 * 1024)
    written = 0
    index = 0
    started = time.time()
    # 以 1024 行为块拼接，减少 Python 层 I/O 次数；日期字符串每 86400 行预生成一次。
    day = 0
    day_prefix = time.strftime("%Y-%m-%d", time.gmtime(START_EPOCH))
    with open(path, "wb") as stream:
        while written < target:
            if index % 86400 == 0:
                day = index // 86400
                day_prefix = time.strftime("%Y-%m-%d", time.gmtime(START_EPOCH + day * 86400))
            block = []
            for _ in range(1024):
                sec = index % 86400
                hh, rem = divmod(sec, 3600)
                mm, ss = divmod(rem, 60)
                level = ("INFO", "ERROR", "WARN", "DEBUG")[index % 4]
                block.append(
                    f"{day_prefix} {hh:02d}:{mm:02d}:{ss:02d} {level} "
                    f"request_id={index} service=api payload payload payload\n"
                )
                index += 1
            data = "".join(block).encode("utf-8")
            stream.write(data)
            written += len(data)
            if index % (1024 * 1000) == 0:
                mb = written / 1024 / 1024
                elapsed = max(0.001, time.time() - started)
                print(
                    f"[dense] {mb:.1f} MiB, {index} lines, {mb / elapsed:.1f} MiB/s",
                    flush=True,
                )
    print(f"[dense] done {path} bytes={written} lines={index}")


if __name__ == "__main__":
    main()

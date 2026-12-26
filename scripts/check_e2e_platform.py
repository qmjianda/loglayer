#!/usr/bin/env python3
"""e2e 预检：检测占用端口的 backend 是否来自其他操作系统。

退出码：
- 0：同平台、探测失败或无法判断（由调用方按普通端口占用处理）
- 3：跨平台 backend（例如 WSL 里连到 Windows 上的 LogLayer）
"""

from __future__ import annotations

import argparse
import json
import platform
import sys
import urllib.request

MISMATCH_EXIT = 3


def fetch_remote_platform(port: int, timeout: float) -> str | None:
    """请求 /health；失败或缺少平台字段时返回 None。"""
    url = f"http://127.0.0.1:{port}/health"
    try:
        with urllib.request.urlopen(url, timeout=timeout) as response:
            payload = json.loads(response.read().decode("utf-8"))
    except (OSError, ValueError):
        return None
    if not isinstance(payload, dict):
        return None
    platform_name = payload.get("platform")
    return platform_name if isinstance(platform_name, str) and platform_name else None


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description="检查占用端口的 LogLayer backend 是否来自其他操作系统"
    )
    parser.add_argument("--port", type=int, default=12345)
    parser.add_argument("--timeout", type=float, default=2.0)
    args = parser.parse_args(argv)

    remote = fetch_remote_platform(args.port, args.timeout)
    if remote is None:
        return 0

    local = platform.system()
    if remote != local:
        print(f"端口 {args.port} 被 {remote} 上的 backend 占用（本机 {local}）")
        return MISMATCH_EXIT
    return 0


if __name__ == "__main__":
    sys.exit(main())

"""SQLite 损坏文件隔离：保留现场并让调用方重建数据库。"""

from __future__ import annotations

import os
import time
from pathlib import Path

_CORRUPTION_MARKERS = (
    "file is not a database",
    "file is encrypted or is not a database",
    "database disk image is malformed",
    "malformed database schema",
    "database corruption",
)


def is_corruption_error(error: BaseException) -> bool:
    """仅把明确的 SQLite 损坏消息视为需要隔离；锁/权限错误不应动文件。"""
    text = str(error).lower()
    return any(marker in text for marker in _CORRUPTION_MARKERS)


def quarantine_database(db_path, label: str) -> Path | None:
    """把损坏的主库及 -wal/-shm 移到带时间戳的旁路文件。

    返回主库被移动到的路径；没有可移动文件时返回 None。
    同名旁路文件已存在时追加序号，避免覆盖上一次保留的现场。
    """
    db_path = Path(db_path)
    base = f"{db_path}.corrupt-{time.strftime('%Y%m%d-%H%M%S')}"
    target = Path(base)
    counter = 1
    while (
        target.exists()
        or Path(f"{target}-wal").exists()
        or Path(f"{target}-shm").exists()
    ):
        target = Path(f"{base}-{counter}")
        counter += 1

    moved = False
    for suffix in ("", "-wal", "-shm"):
        source = Path(f"{db_path}{suffix}")
        if not source.exists():
            continue
        try:
            os.replace(source, Path(f"{target}{suffix}"))
            moved = True
        except OSError as error:
            print(f"[{label}] Failed to quarantine {source}: {error}")
            if suffix == "":
                raise
            try:
                source.unlink()
            except OSError:
                pass

    if moved:
        print(f"[{label}] Corrupt database quarantined: {db_path} -> {target}")
        return target
    return None

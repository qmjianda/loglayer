"""压缩日志只读支持：将 .gz 流式解压到缓存文件，供现有 mmap 索引管线读取。

缓存位于工作区 `.loglayer/decompressed/`（不可写时回退系统临时目录），
按源文件真实路径 + mtime_ns + size 快照键命名：未变化复用，源变化生成新缓存
并清理同一源的旧缓存。原始 `.gz` 文件不会被修改。
"""

from __future__ import annotations

import gzip
import hashlib
import os
import shutil
import tempfile
import zlib
from pathlib import Path

GZIP_SUFFIX = ".gz"
_COPY_CHUNK_BYTES = 1024 * 1024


def is_gzip_path(path: str) -> bool:
    """按扩展名识别 gzip 日志（大小写不敏感）。"""
    return str(path).lower().endswith(GZIP_SUFFIX)


def _cache_dir(workspace_dir: str | None) -> Path:
    if workspace_dir:
        return Path(workspace_dir) / ".loglayer" / "decompressed"
    return Path(tempfile.gettempdir()) / "loglayer-decompressed"


def _snapshot_ids(source_path: str) -> tuple[str, str]:
    real_path = os.path.realpath(source_path)
    stat = os.stat(source_path)
    source_id = hashlib.sha256(real_path.encode("utf-8")).hexdigest()[:16]
    snapshot = hashlib.sha256(
        f"{stat.st_mtime_ns}|{stat.st_size}".encode("utf-8")
    ).hexdigest()[:12]
    return source_id, snapshot


def _decompress_to(source_path: str, target: Path) -> None:
    """流式解压到同目录临时文件后原子替换，失败不留半成品。"""
    fd, temp_name = tempfile.mkstemp(
        prefix=".tmp-", suffix=".log", dir=str(target.parent)
    )
    os.close(fd)
    try:
        with open(source_path, "rb") as raw:
            with gzip.GzipFile(fileobj=raw, mode="rb") as stream:
                with open(temp_name, "wb") as output:
                    shutil.copyfileobj(stream, output, _COPY_CHUNK_BYTES)
        os.replace(temp_name, target)
    except BaseException:
        try:
            os.unlink(temp_name)
        except OSError:
            pass
        raise


def _cleanup_stale(cache_dir: Path, source_id: str, keep: Path) -> None:
    try:
        for entry in cache_dir.glob(f"{source_id}-*.log"):
            if entry == keep:
                continue
            try:
                entry.unlink()
            except OSError:
                pass
    except OSError:
        pass


def _prepare_in_dir(
    source_path: str, cache_dir: Path, source_id: str, snapshot: str, keep: bool
) -> Path:
    cache_dir.mkdir(parents=True, exist_ok=True)
    target = cache_dir / f"{source_id}-{snapshot}.log"
    if not target.is_file():
        _decompress_to(source_path, target)
    if keep:
        _cleanup_stale(cache_dir, source_id, target)
    return target


def _cleanup_empty_dirs(cache_dir: Path) -> None:
    """解压失败时清理本次新建的空缓存目录（及空的 .loglayer 父目录）。"""
    try:
        cache_dir.rmdir()
    except OSError:
        return
    if cache_dir.parent.name == ".loglayer":
        try:
            cache_dir.parent.rmdir()
        except OSError:
            pass


def _cleanup_failed_primary(primary_dir: Path, dir_existed: bool, parent_existed: bool) -> None:
    if dir_existed:
        return
    _cleanup_empty_dirs(primary_dir)
    if not parent_existed:
        try:
            primary_dir.parent.rmdir()
        except OSError:
            pass


def materialize_gzip(source_path: str, workspace_dir: str | None) -> str:
    """返回源 .gz 对应解压缓存文件路径（存在则复用）。"""
    source_id, snapshot = _snapshot_ids(source_path)
    primary_dir = _cache_dir(workspace_dir)
    dir_existed = primary_dir.exists()
    parent_existed = primary_dir.parent.exists()
    try:
        target = _prepare_in_dir(
            source_path, primary_dir, source_id, snapshot, keep=True
        )
    except (gzip.BadGzipFile, EOFError, zlib.error):
        # 损坏/截断 gzip 属确定性失败：不做临时目录重试，并清理本次新建空目录
        _cleanup_failed_primary(primary_dir, dir_existed, parent_existed)
        raise
    except OSError:
        _cleanup_failed_primary(primary_dir, dir_existed, parent_existed)
        # 工作区缓存不可写时回退系统临时目录
        fallback_dir = _cache_dir(None)
        target = _prepare_in_dir(
            source_path, fallback_dir, source_id, snapshot, keep=True
        )
    return str(target.resolve())

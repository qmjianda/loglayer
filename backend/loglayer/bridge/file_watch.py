"""本地日志版本探测，不修改会话或行索引。"""

import os
import re
import stat
from array import array
from dataclasses import dataclass
from pathlib import Path
from typing import BinaryIO, Literal

from loglayer.encoding import (
    DETECTION_SAMPLE_BYTES,
    bom_length,
    detect_encoding,
    get_encoding_info,
)
from loglayer.local_file import open_log_reader

_SAMPLE_BYTES = 4096
_SCAN_CHUNK_BYTES = 1024 * 1024
Change = Literal["unchanged", "append", "truncate", "replace", "rewrite", "unavailable"]


def _identity(info: os.stat_result) -> tuple[int, int] | None:
    return (info.st_dev, info.st_ino) if info.st_ino else None


def _fingerprint(info: os.stat_result) -> tuple[int, int, int]:
    return info.st_size, info.st_mtime_ns, info.st_ctime_ns


def _samples(handle: BinaryIO, size: int) -> tuple[bytes, bytes]:
    length = min(size, _SAMPLE_BYTES)
    if not length:
        return b"", b""
    position = handle.tell()
    try:
        handle.seek(0)
        head = handle.read(length)
        if size == length:
            tail = head
        else:
            handle.seek(size - length)
            tail = handle.read(length)
        if len(head) != length or len(tail) != length:
            raise OSError("File changed while reading watch samples")
        return head, tail
    finally:
        handle.seek(position)


@dataclass(frozen=True)
class FileSnapshot:
    identity: tuple[int, int] | None
    size: int
    mtime_ns: int
    ctime_ns: int
    samples: tuple[bytes, bytes]

    def matches(self, info: os.stat_result) -> bool:
        return (
            self.identity is not None
            and self.identity == _identity(info)
            and (self.size, self.mtime_ns, self.ctime_ns) == _fingerprint(info)
        )


class WatchReader:
    """会话独占读取器；调用方在会话读锁下使用。"""

    def __init__(self, handle: BinaryIO):
        self.handle = handle

    def validate(self, snapshot: FileSnapshot | None) -> None:
        info = os.fstat(self.handle.fileno())
        if snapshot is not None and (
            snapshot.matches(info)
            or (
                snapshot.identity is not None
                and snapshot.identity == _identity(info)
                and info.st_size > snapshot.size
                and _samples(self.handle, snapshot.size) == snapshot.samples
            )
        ):
            return
        raise OSError("Committed file view is unavailable")

    def read(self, start: int, end: int, eof: int, limit: int) -> bytes:
        if not 0 <= start <= end <= eof:
            raise OSError("Read outside committed file view")
        length = min(end - start, limit)
        self.handle.seek(start)
        data = self.handle.read(length)
        if len(data) != length:
            raise OSError("File shortened while reading committed view")
        return data


def capture_snapshot(handle: BinaryIO) -> FileSnapshot:
    info = os.fstat(handle.fileno())
    if not stat.S_ISREG(info.st_mode):
        raise OSError("Only regular files can be watched")
    samples = _samples(handle, info.st_size)
    if _fingerprint(info) != _fingerprint(os.fstat(handle.fileno())):
        raise OSError("File changed while establishing watch baseline")
    return FileSnapshot(_identity(info), *_fingerprint(info), samples)


def capture_index_baseline(handle: BinaryIO, indexed_size: int) -> FileSnapshot | None:
    """只记录与本次索引读取范围一致的基线；不确定时由监视重建。"""
    try:
        snapshot = capture_snapshot(handle)
    except OSError:
        return None
    return snapshot if snapshot.size == indexed_size else None


def classify_change(path: str | Path, baseline: FileSnapshot | None) -> Change:
    try:
        # 不打开已知的非普通文件，例如可能阻塞的命名管道。
        if not stat.S_ISREG(os.stat(path).st_mode):
            return "unavailable"
        with open_log_reader(path) as handle:
            return _classify_handle(handle, os.fstat(handle.fileno()), baseline)
    except OSError:
        return "unavailable"


def _classify_handle(handle, info, baseline: FileSnapshot | None) -> Change:
    if not stat.S_ISREG(info.st_mode):
        return "unavailable"
    if baseline is None or baseline.identity is None or _identity(info) is None:
        return "rewrite"
    if baseline.identity != _identity(info):
        return "replace"
    if info.st_size < baseline.size:
        return "truncate"
    if info.st_size == baseline.size:
        return "unchanged" if baseline.matches(info) else "rewrite"
    return "append" if _samples(handle, baseline.size) == baseline.samples else "rewrite"


@dataclass(frozen=True)
class AppendDelta:
    offsets: array
    touched_last_line: bool

    @property
    def new_lines(self) -> int:
        return len(self.offsets)


def scan_append(
    handle: BinaryIO,
    old_size: int,
    end: int,
    ended_with_newline: bool,
    line_break: bytes = b"\n",
    bom_skip: int = 0,
) -> AppendDelta:
    """扫描 [old_size, end)，只返回可追加到历史索引的偏移。

    line_break 为编码的换行字节序列（UTF-16 为两字节）；bom_skip 用于
    全量扫描时跳过文件头 BOM（old_size=0）。
    """
    if not 0 <= old_size <= end:
        raise ValueError("Invalid append range")
    offsets = array("Q")
    if end == old_size:
        return AppendDelta(offsets, False)
    touched_last_line = old_size > 0 and not ended_with_newline
    if not touched_last_line:
        offsets.append(bom_skip if old_size == 0 else old_size)
    handle.seek(old_size)
    position = old_size
    carry = b""
    pattern = re.compile(re.escape(line_break))
    while position < end:
        size = min(end - position, _SCAN_CHUNK_BYTES)
        chunk = handle.read(size)
        if len(chunk) != size:
            raise OSError("File shortened while indexing appended bytes")
        window = carry + chunk
        window_start = position - len(carry)
        for match in pattern.finditer(window):
            next_line = window_start + match.end()
            # 跳过上一块已处理过的完整匹配；当前块内只保留 < end 的行首偏移
            if next_line <= position:
                continue
            if next_line < end:
                offsets.append(next_line)
        carry = window[-(len(line_break) - 1) :] if len(line_break) > 1 else b""
        position += size
    return AppendDelta(offsets, touched_last_line)


@dataclass
class WatchCandidate:
    handle: BinaryIO
    snapshot: FileSnapshot
    change: Change
    delta: AppendDelta
    encoding: str = "utf-8"
    encoding_source: str = "fallback"

    def validate(self, path: str) -> None:
        WatchReader(self.handle).validate(self.snapshot)
        info = os.stat(path)
        if _identity(info) != self.snapshot.identity or info.st_size < self.snapshot.size:
            raise OSError("File replaced or shortened while refreshing")


def build_watch_candidate(
    path: str,
    baseline: FileSnapshot | None,
    *,
    encoding: str = "utf-8",
    encoding_source: str = "fallback",
    allow_redetect: bool = False,
) -> WatchCandidate:
    if not stat.S_ISREG(os.stat(path).st_mode):
        raise OSError("File is temporarily unavailable")
    handle = open_log_reader(path)
    try:
        info = os.fstat(handle.fileno())
        change = _classify_handle(handle, info, baseline)
        snapshot = capture_snapshot(handle)
        if not snapshot.matches(info):
            raise OSError("File changed while checking for updates")
        effective_encoding = encoding
        effective_source = encoding_source
        if allow_redetect and change in ("replace", "rewrite", "truncate"):
            head_len = min(snapshot.size, DETECTION_SAMPLE_BYTES)
            handle.seek(0)
            head = handle.read(head_len)
            if len(head) != head_len:
                raise OSError("File changed while detecting encoding")
            detection = detect_encoding(head)
            effective_encoding = detection.encoding
            effective_source = detection.source
        spec = get_encoding_info(effective_encoding)
        old_size = baseline.size if change == "append" and baseline is not None else 0
        if change == "unchanged":
            delta = AppendDelta(array("Q"), False)
        else:
            ended_with_newline = old_size == 0 or (
                baseline is not None and baseline.samples[1].endswith(spec.line_break)
            )
            delta = scan_append(
                handle,
                old_size,
                snapshot.size,
                ended_with_newline,
                line_break=spec.line_break,
                bom_skip=bom_length(snapshot.samples[0], effective_encoding),
            )
        candidate = WatchCandidate(
            handle,
            snapshot,
            change,
            delta,
            encoding=effective_encoding,
            encoding_source=effective_source,
        )
        return candidate
    except BaseException:
        handle.close()
        raise

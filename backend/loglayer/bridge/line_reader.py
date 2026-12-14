"""基于行偏移的整行读取器，供时间索引/预过滤使用。

读取语义与 ``PipelineWorker`` 从 ripgrep stdout 读取的行保持一致：
- 只去掉行尾 ``\\n``，保留 ``\\r``（与 rg 输出一致）；
- UTF-8 解码时使用 ``errors="ignore"``；
- 不做 10KB 截断（过滤语义需要完整行）。
"""

from __future__ import annotations

from array import array
from typing import Callable

from loglayer.encoding import decode_bytes, is_ascii_compatible


class LineReader:
    def __init__(
        self,
        offsets: array,
        size: int,
        read_bytes: Callable[[int, int, int], bytes] | None = None,
        mmap_obj=None,
        encoding: str = "utf-8",
    ):
        self._offsets = offsets
        self._size = int(size)
        self._read_bytes = read_bytes
        self._mmap = mmap_obj
        self.encoding = encoding
        self.line_count = len(offsets)

    @property
    def byte_searchable(self) -> bool:
        """ASCII 兼容单字节编码可按字节跑 UTF-8 ASCII 正则快速路径。"""
        return is_ascii_compatible(self.encoding)

    @property
    def mmap_obj(self):
        return self._mmap

    @property
    def offsets(self):
        return self._offsets

    @property
    def size(self) -> int:
        return self._size

    def _read(self, start: int, end: int) -> bytes:
        if end <= start:
            return b""
        if self._mmap is not None:
            return self._mmap[start:end]
        if self._read_bytes is None:
            return b""
        return self._read_bytes(start, end, end - start)

    def read_line_bytes(self, index: int) -> bytes:
        if index < 0 or index >= self.line_count:
            return b""
        offsets = self._offsets
        start = int(offsets[index])
        end = int(offsets[index + 1]) if index + 1 < self.line_count else self._size
        mmap_obj = self._mmap
        if mmap_obj is not None:
            data = mmap_obj[start:end]
        elif self._read_bytes is not None:
            data = self._read_bytes(start, end, end - start)
        else:
            data = b""
        if data.endswith(b"\n"):
            data = data[:-1]
        return data

    def read_prefix(self, index: int, max_bytes: int) -> tuple[bytes, bool]:
        """读取行首至多 max_bytes；complete 表示已覆盖整行。"""
        if index < 0 or index >= self.line_count:
            return b"", True
        offsets = self._offsets
        start = int(offsets[index])
        end = int(offsets[index + 1]) if index + 1 < self.line_count else self._size
        limit = end if end - start <= max_bytes else start + max_bytes
        mmap_obj = self._mmap
        if mmap_obj is not None:
            data = mmap_obj[start:limit]
        elif self._read_bytes is not None:
            data = self._read_bytes(start, limit, limit - start)
        else:
            data = b""
        complete = limit >= end
        if complete and data.endswith(b"\n"):
            data = data[:-1]
        return data, complete

    def read_line(self, index: int) -> str:
        return decode_bytes(
            self.read_line_bytes(index), self.encoding, errors="ignore"
        )

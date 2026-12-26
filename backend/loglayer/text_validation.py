"""严格文本校验、策略转换与受管快照发布。

展示路径使用 ``errors="replace"`` 读取日志；本模块是独立的校验/转换事实源，
只通过流式严格解码判断文本是否合法，并为确认后的有损转换生成新的合法文本。
"""

from __future__ import annotations

import codecs
import copy
import hashlib
import json
import os
import tempfile
import threading
import time
import uuid
from collections import OrderedDict
from dataclasses import dataclass
from typing import BinaryIO, Callable

from loglayer.encoding import (
    DETECTION_SAMPLE_BYTES,
    SUPPORTED_ENCODINGS,
    detect_encoding,
    get_encoding_info,
    normalize_encoding,
)

INSPECTION_SCHEMA_VERSION = 1
CONVERSION_SCHEMA_VERSION = 1
DEFAULT_POLICY_ID = "replace-invalid-nul-v1"
REPLACEMENT_CHAR = "\ufffd"
NUL_VISIBLE_CHAR = "\u2400"
_INVALID_NON_UTF16 = "invalid"

# 只在完整解码失败后使用；阈值集中在这里，避免散落魔法数。
BINARY_SIGNATURES: tuple[bytes, ...] = (
    b"\x7fELF",
    b"MZ\x90\x00",
    b"\xfe\xed\xfa\xce",
    b"\xfe\xed\xfa\xcf",
    b"\xce\xfa\xed\xfe",
    b"\xcf\xfa\xed\xfe",
    b"\xca\xfe\xba\xbe",
    b"\x89PNG\r\n\x1a\n",
    b"\xff\xd8\xff",
    b"GIF87a",
    b"GIF89a",
    b"PK\x03\x04",
    b"PK\x05\x06",
    b"PK\x07\x08",
    b"%PDF-",
    b"\x1f\x8b",
    b"BZh",
    b"\xfd7zXZ\x00",
    b"7z\xbc\xaf\x27\x1c",
    b"Rar!\x1a\x07",
    b"SQLite format 3\x00",
)


@dataclass(frozen=True)
class TextPolicy:
    id: str
    label: str
    description: str
    lossy: bool = True


@dataclass(frozen=True)
class BinaryThresholds:
    max_control_ratio: float = 0.25
    min_text_ratio: float = 0.60
    max_replacement_ratio: float = 0.35


POLICIES: dict[str, TextPolicy] = {
    DEFAULT_POLICY_ID: TextPolicy(
        id=DEFAULT_POLICY_ID,
        label="替换非法字节与 NUL",
        description=(
            "每个无法解码的字节替换为 U+FFFD（�），"
            "解码得到的 NUL 替换为 U+2400（␀）；其余字符与换行保持不变。"
        ),
    )
}
BINARY_THRESHOLDS = BinaryThresholds()
SAFE_PREVIEW_CHARS = 4096
_COPY_CHUNK_BYTES = 1024 * 1024
_ALLOWED_TEXT_WHITESPACE = {"\t", "\n", "\r", "\x0c", "\x1b"}


class ConversionCancelled(Exception):
    """转换被调用方取消。"""


class ConversionSourceChanged(Exception):
    """确认后的源文件快照已不再匹配。"""


class ConversionOutputInvalid(Exception):
    """转换输出复检失败。"""


# 校验结果按源版本（真实路径、设备/inode、大小、mtime、请求编码）做有界缓存。
# 缓存只是重复打开的加速层，权限白名单始终在调用入口校验，缓存命中不绕过。
INSPECTION_CACHE_MAX_ENTRIES = 64
MAX_CONCURRENT_INSPECTIONS = 2
_INSPECTION_CACHE: "OrderedDict[tuple, dict]" = OrderedDict()
_INSPECTION_CACHE_LOCK = threading.RLock()
_INSPECTION_SEMAPHORE = threading.BoundedSemaphore(MAX_CONCURRENT_INSPECTIONS)

_O_BINARY = getattr(os, "O_BINARY", 0)
_MANAGED_DIR_MODE = 0o700
_MANAGED_FILE_MODE = 0o600


def clear_inspection_cache() -> None:
    with _INSPECTION_CACHE_LOCK:
        _INSPECTION_CACHE.clear()


def _inspection_cache_get(key: tuple) -> dict | None:
    with _INSPECTION_CACHE_LOCK:
        cached = _INSPECTION_CACHE.get(key)
        if cached is None:
            return None
        _INSPECTION_CACHE.move_to_end(key)
        return copy.deepcopy(cached)


def _inspection_cache_put(key: tuple, result: dict) -> None:
    with _INSPECTION_CACHE_LOCK:
        _INSPECTION_CACHE[key] = copy.deepcopy(result)
        _INSPECTION_CACHE.move_to_end(key)
        while len(_INSPECTION_CACHE) > INSPECTION_CACHE_MAX_ENTRIES:
            _INSPECTION_CACHE.popitem(last=False)


def _inspection_cache_key(
    path: str, stat_result: os.stat_result, requested_encoding: str | None
) -> tuple:
    return (
        path,
        int(stat_result.st_dev),
        int(stat_result.st_ino),
        int(stat_result.st_size),
        int(stat_result.st_mtime_ns),
        requested_encoding or "auto",
    )


def _managed_dir_ready(path: str) -> bool:
    """创建受管目录并验证可写；目录权限保持仅服务账号访问。"""
    os.makedirs(path, mode=_MANAGED_DIR_MODE, exist_ok=True)
    try:
        os.chmod(path, _MANAGED_DIR_MODE)
    except OSError:
        pass
    probe = os.path.join(path, f".probe-{uuid.uuid4().hex}")
    try:
        fd = os.open(probe, os.O_WRONLY | os.O_CREAT | os.O_EXCL | _O_BINARY, _MANAGED_FILE_MODE)
        os.close(fd)
    finally:
        try:
            if os.path.exists(probe):
                os.remove(probe)
        except OSError:
            pass
    return True


def fallback_conversion_dir() -> str:
    """工作区只读/不可写时使用的受管应用临时目录。"""
    uid = os.getuid() if hasattr(os, "getuid") else os.environ.get("USERNAME") or "user"
    return os.path.join(tempfile.gettempdir(), f"loglayer-{uid}", "converted")


def resolve_conversion_output_dir(source_path: str) -> str:
    """优先工作区 `.loglayer/converted`，不可写或逃逸源目录时回退受管临时目录。"""
    source_dir = os.path.dirname(source_path)
    primary = os.path.join(source_dir, ".loglayer", "converted")
    expected = os.path.join(os.path.realpath(source_dir), ".loglayer", "converted")
    try:
        # 拒绝源目录内 `.loglayer`/`converted` 被符号链接替换后写到源目录之外。
        if os.path.realpath(primary) != expected:
            raise OSError("managed conversion directory escapes source directory")
        _managed_dir_ready(primary)
        if os.path.realpath(primary) != expected:
            raise OSError("managed conversion directory changed during creation")
        return primary
    except OSError:
        fallback = fallback_conversion_dir()
        _managed_dir_ready(fallback)
        return fallback


def cleanup_startup_conversions() -> None:
    """清理崩溃遗留的转换临时文件与无记录派生文件（启动时调用）。"""
    _cleanup_orphans(fallback_conversion_dir(), startup=True)
    if os.path.isdir(fallback_conversion_dir()):
        try:
            os.chmod(fallback_conversion_dir(), _MANAGED_DIR_MODE)
        except OSError:
            pass


class _TextScanner:
    """一个策略状态机：严格解码、统计定位并产出转换后的文本。"""

    def __init__(
        self,
        encoding: str,
        *,
        output: BinaryIO | None = None,
        preview_limit: int = SAFE_PREVIEW_CHARS,
        source_hasher=None,
        output_hasher=None,
    ):
        self.spec = get_encoding_info(encoding)
        self.codec = self.spec.python_codec
        self.unit = 2 if self.codec.startswith("utf-16") else 1
        self.output = output
        self.preview_limit = max(0, int(preview_limit))
        self.preview_parts: list[str] = []
        self.preview_length = 0
        self.preview_truncated = False
        self.invalid_bytes = 0
        self.nul_count = 0
        self.control_count = 0
        self.total_chars = 0
        self.max_invalid_span = 0
        self.newlines = 0
        self.samples: list[dict] = []
        self.max_samples = 12
        self.current_line = 1
        self.source_hasher = source_hasher
        self.output_hasher = output_hasher
        self.input_bytes = 0
        self.output_bytes = 0
        self.first_output = True
        self._pending = bytearray()
        self._pending_offset = 0

    # ---- 对外入口 ----
    def feed(self, chunk: bytes, base_offset: int) -> None:
        if not chunk:
            return
        self.input_bytes += len(chunk)
        if self.source_hasher is not None:
            self.source_hasher.update(chunk)
        if self._pending:
            base_offset = self._pending_offset
            data = bytes(self._pending) + chunk
            self._pending.clear()
        else:
            data = chunk
        try:
            text = data.decode(self.codec, "strict")
        except UnicodeDecodeError as exc:
            prefix_len = exc.start
            if prefix_len > 0:
                prefix = data[:prefix_len].decode(self.codec, "strict")
                self._emit_text(prefix, base_offset)
            rest = data[prefix_len:]
            if rest and self._is_incomplete(rest):
                self._pending = bytearray(rest)
                self._pending_offset = base_offset + prefix_len
                return
            if rest:
                self._feed_bytewise(rest, base_offset + prefix_len)
            return
        self._emit_text(text, base_offset)

    def finish(self) -> None:
        if not self._pending:
            return
        remaining = bytes(self._pending)
        self._pending.clear()
        self._record_invalid(self._pending_offset, len(remaining))
        self._emit_transformed(REPLACEMENT_CHAR * len(remaining), len(remaining))

    # ---- 解码细节 ----
    def _is_incomplete(self, data: bytes) -> bool:
        decoder = codecs.getincrementaldecoder(self.codec)("strict")
        try:
            decoder.decode(data, final=False)
            return True
        except UnicodeDecodeError:
            return False

    def _feed_bytewise(self, data: bytes, base_offset: int) -> None:
        for index, byte in enumerate(data):
            if not self._pending:
                self._pending_offset = base_offset + index
            self._pending.append(byte)
            while self._pending:
                pending = bytes(self._pending)
                try:
                    text = pending.decode(self.codec, "strict")
                except UnicodeDecodeError:
                    if self._is_incomplete(pending):
                        break
                    consume = self.unit if len(pending) >= self.unit else 1
                    self._record_invalid(self._pending_offset, consume)
                    self._emit_transformed(
                        REPLACEMENT_CHAR * consume, consume, offset=self._pending_offset
                    )
                    del self._pending[:consume]
                    self._pending_offset += consume
                    continue
                self._emit_text(text, self._pending_offset)
                self._pending_offset += len(self._pending)
                self._pending.clear()

    def _record_invalid(self, offset: int, count: int) -> None:
        self.invalid_bytes += count
        if count > self.max_invalid_span:
            self.max_invalid_span = count
        self._add_sample(offset, "invalid_byte", count)

    def _add_sample(self, offset: int, kind: str, length: int) -> None:
        if len(self.samples) >= self.max_samples:
            return
        self.samples.append(
            {
                "byteOffset": int(offset),
                "line": int(self.current_line),
                "kind": kind,
                "length": int(length),
            }
        )

    def _emit_text(self, text: str, byte_offset: int) -> None:
        if not text:
            return
        if self.first_output:
            if text.startswith("\ufeff"):
                try:
                    byte_offset += len("\ufeff".encode(self.codec))
                except (UnicodeEncodeError, LookupError):
                    pass
                text = text[1:]
                if not text:
                    return
            self.first_output = False
        null_positions = []
        if "\x00" in text:
            start = 0
            while True:
                idx = text.find("\x00", start)
                if idx < 0:
                    break
                null_positions.append(idx)
                start = idx + 1
            self.nul_count += len(null_positions)
            for idx in null_positions:
                if len(self.samples) >= self.max_samples:
                    break
                # 仅对首批样本计算精确字节偏移；避免热路径反复编码长文本。
                try:
                    exact = byte_offset + len(text[:idx].encode(self.codec))
                except (UnicodeEncodeError, LookupError):
                    exact = byte_offset
                self._add_sample(exact, "nul", 1)
        self.total_chars += len(text)
        self.newlines += text.count("\n")
        self.control_count += sum(
            1
            for ch in text
            if ord(ch) < 32 and ch not in _ALLOWED_TEXT_WHITESPACE and ch != "\x00"
        )
        transformed = text.replace("\x00", NUL_VISIBLE_CHAR) if null_positions else text
        self._write_transformed(transformed)

    def _emit_transformed(self, text: str, count: int, *, offset: int | None = None) -> None:
        if not text:
            return
        self.total_chars += count
        self.newlines += text.count("\n")
        self._write_transformed(text)

    def _write_transformed(self, text: str) -> None:
        self._append_preview(text)
        if self.output is not None:
            encoded = text.encode("utf-8")
            self.output.write(encoded)
            self.output_bytes += len(encoded)
            if self.output_hasher is not None:
                self.output_hasher.update(encoded)

    def _append_preview(self, text: str) -> None:
        if self.preview_length >= self.preview_limit:
            self.preview_truncated = True
            return
        remaining = self.preview_limit - self.preview_length
        if len(text) <= remaining:
            self.preview_parts.append(text)
            self.preview_length += len(text)
        else:
            self.preview_parts.append(text[:remaining])
            self.preview_length += remaining
            self.preview_truncated = True

    def preview(self) -> str:
        return "".join(self.preview_parts)

    def line_count(self) -> int:
        if self.total_chars <= 0:
            return 0
        last_is_newline = bool(self.preview_parts) and False
        # newline 计数来自解码输入；末尾无换行时额外一行（与展示层一致）。
        return self.newlines + (0 if last_is_newline else 1)

    def metrics(self) -> dict:
        replacement = self.invalid_bytes + self.nul_count
        denom = max(1, self.total_chars)
        valid_like = max(0, self.total_chars - replacement - self.control_count)
        return {
            "totalChars": self.total_chars,
            "inputBytes": self.input_bytes,
            "outputBytes": self.output_bytes,
            "invalidBytes": self.invalid_bytes,
            "nulCount": self.nul_count,
            "maxInvalidSpan": self.max_invalid_span,
            "controlRatio": self.control_count / denom,
            "validTextRatio": valid_like / denom,
            "replacementRatio": replacement / denom,
        }


def _scan_handle(
    handle: BinaryIO,
    encoding: str,
    *,
    cutoff: int | None = None,
    chunk_size: int = _COPY_CHUNK_BYTES,
    output: BinaryIO | None = None,
    preview_limit: int = SAFE_PREVIEW_CHARS,
    progress_cb: Callable[[int, int], None] | None = None,
    cancel_check: Callable[[], bool] | None = None,
    source_hasher=None,
    output_hasher=None,
) -> _TextScanner:
    if chunk_size <= 0:
        raise ValueError("chunk_size must be positive")
    hasher = source_hasher if source_hasher is not None else hashlib.sha256()
    out_hasher = output_hasher if output_hasher is not None else (
        hashlib.sha256() if output is not None else None
    )
    scanner = _TextScanner(
        encoding,
        output=output,
        preview_limit=preview_limit,
        source_hasher=hasher,
        output_hasher=out_hasher,
    )
    start = handle.tell()
    limit = cutoff
    if limit is None:
        try:
            current = os.fstat(handle.fileno())
            limit = max(0, current.st_size - start)
        except (OSError, AttributeError):
            limit = None
    read_total = 0
    try:
        while limit is None or read_total < limit:
            if cancel_check is not None and cancel_check():
                raise ConversionCancelled()
            want = chunk_size if limit is None else min(chunk_size, limit - read_total)
            if want <= 0:
                break
            chunk = handle.read(want)
            if not chunk:
                break
            scanner.feed(chunk, start + read_total)
            read_total += len(chunk)
            if progress_cb is not None:
                progress_cb(read_total, limit if limit is not None else read_total)
    except Exception:
        raise
    scanner.finish()
    scanner.input_sha256 = hasher.hexdigest()
    scanner.output_sha256 = out_hasher.hexdigest() if out_hasher is not None else None
    return scanner


def _snapshot_from_stat(path: str, stat_result: os.stat_result, cutoff: int, digest: str) -> dict:
    return {
        "path": path,
        "device": int(stat_result.st_dev),
        "inode": int(stat_result.st_ino),
        "size": int(stat_result.st_size),
        "mtimeMs": int(stat_result.st_mtime_ns // 1_000_000),
        "cutoffByte": int(cutoff),
        "sha256": digest,
    }


def _binary_signature(sample: bytes) -> bool:
    return any(sample.startswith(sig) for sig in BINARY_SIGNATURES)


def _classify_binary(scanner: _TextScanner, sample: bytes) -> tuple[bool, str]:
    if _binary_signature(sample):
        return True, "binary_signature"
    metrics = scanner.metrics()
    thresholds = BINARY_THRESHOLDS
    if metrics["totalChars"] <= 0:
        return True, "empty_binary"
    if (
        metrics["controlRatio"] > thresholds.max_control_ratio
        or metrics["validTextRatio"] < thresholds.min_text_ratio
        or metrics["replacementRatio"] > thresholds.max_replacement_ratio
    ):
        return True, "binary_content"
    return False, "invalid_text"


def _quick_sample_valid(sample: bytes, encoding: str, hasher=None) -> bool:
    """仅用样本筛选候选编码；最终合法性仍由完整扫描确认。"""
    spec = get_encoding_info(encoding)
    decoder = codecs.getincrementaldecoder(spec.python_codec)("strict")
    try:
        text = decoder.decode(sample, final=False)
    except UnicodeDecodeError:
        return False
    return "\x00" not in text


def _looks_like_utf16(sample: bytes, encoding: str) -> bool:
    """自动检测时只接受具有 UTF-16 零字节分布特征的候选。

    避免把仅尾部含 NUL 的损坏 UTF-8 日志按偶数长度误判为 UTF-16。
    """
    if encoding not in ("utf-16-le", "utf-16-be"):
        return True
    if encoding == "utf-16-le" and sample.startswith(b"\xff\xfe"):
        return True
    if encoding == "utf-16-be" and sample.startswith(b"\xfe\xff"):
        return True
    if len(sample) < 4:
        return False
    pairs = len(sample) // 2
    threshold = max(2, int(pairs * 0.1))
    even_nuls = sample[0::2].count(0)
    odd_nuls = sample[1::2].count(0)
    if encoding == "utf-16-le":
        return odd_nuls >= threshold and odd_nuls > even_nuls * 8
    return even_nuls >= threshold and even_nuls > odd_nuls * 8


def _full_validate_handle(
    handle: BinaryIO,
    encoding: str,
    *,
    chunk_size: int = _COPY_CHUNK_BYTES,
    cancel_check: Callable[[], bool] | None = None,
) -> _TextScanner:
    handle.seek(0)
    return _scan_handle(
        handle,
        encoding,
        chunk_size=chunk_size,
        cancel_check=cancel_check,
        preview_limit=SAFE_PREVIEW_CHARS,
    )


def inspect_log_file(
    file_path: str,
    requested_encoding: str | None = None,
    *,
    chunk_size: int = _COPY_CHUNK_BYTES,
    cancel_check: Callable[[], bool] | None = None,
) -> dict:
    """完整严格校验并返回版本化检查结果；只读、无持久化副作用。"""
    path = os.path.abspath(os.path.realpath(file_path))
    if requested_encoding not in (None, "", "auto"):
        canonical_requested = normalize_encoding(requested_encoding)
        if canonical_requested is None:
            raise ValueError(f"Unsupported encoding: {requested_encoding!r}")
    else:
        canonical_requested = None

    with open(path, "rb") as handle:
        stat_result = os.fstat(handle.fileno())
        cache_key = _inspection_cache_key(path, stat_result, canonical_requested)
        cached = _inspection_cache_get(cache_key)
        if cached is not None:
            return cached

        # 校验属于受控 CPU/IO 重任务，有界并发；等待时不持有桥接锁。
        with _INSPECTION_SEMAPHORE:
            cached = _inspection_cache_get(cache_key)
            if cached is not None:
                return cached

            def remember(result: dict) -> dict:
                _inspection_cache_put(cache_key, result)
                return result

            sample = handle.read(min(DETECTION_SAMPLE_BYTES, max(0, stat_result.st_size)))
            handle.seek(0)
            if canonical_requested is not None:
                primary = canonical_requested
                primary_source = "user"
                primary_confidence = 1.0
            else:
                detected = detect_encoding(sample)
                primary = detected.encoding
                primary_source = detected.source
                primary_confidence = detected.confidence

            hasher = hashlib.sha256()
            snapshot_limit = max(0, int(stat_result.st_size))
            scanner = _scan_handle(
                handle,
                primary,
                cutoff=snapshot_limit,
                chunk_size=chunk_size,
                cancel_check=cancel_check,
                source_hasher=hasher,
            )
            digest = scanner.input_sha256
            snapshot = _snapshot_from_stat(path, stat_result, scanner.input_bytes, digest)
            requested_label = canonical_requested or "auto"
            metrics = scanner.metrics()

            def base_result(status: str, encoding_id: str, **extra) -> dict:
                info = get_encoding_info(encoding_id)
                payload = {
                    "schemaVersion": INSPECTION_SCHEMA_VERSION,
                    "status": status,
                    "encoding": info.id,
                    "encodingLabel": info.label,
                    "requestedEncoding": requested_label,
                    "invalidBytes": scanner.invalid_bytes,
                    "nulCount": scanner.nul_count,
                    "maxInvalidSpan": scanner.max_invalid_span,
                    "samples": list(scanner.samples),
                    "convertible": False,
                    "policies": [],
                    "preview": scanner.preview(),
                    "previewTruncated": bool(scanner.preview_truncated),
                    "snapshot": snapshot,
                    "metrics": metrics,
                }
                payload.update(extra)
                return payload

            if scanner.invalid_bytes == 0 and scanner.nul_count == 0:
                if scanner.total_chars > 0:
                    is_binary, binary_reason = _classify_binary(scanner, sample)
                    if is_binary:
                        return remember(
                            base_result(
                                "binary",
                                primary,
                                convertible=False,
                                reason=binary_reason,
                            )
                        )
                return remember(
                    base_result(
                        "valid",
                        primary,
                        encodingSource=primary_source,
                        confidence=primary_confidence,
                        policyId=None,
                        reason="valid_text",
                    )
                )

            # 首选编码失败：先尝试其他受支持编码。任一编码完整合法时直接归为
            # valid（自动模式）或 encoding_mismatch（显式错选），不进入有损转换。
            alternate_candidates: list[str] = []
            primary_bom = get_encoding_info(primary).bom
            primary_has_matching_bom = bool(primary_bom) and sample.startswith(primary_bom)
            for item in SUPPORTED_ENCODINGS:
                if item.id == primary or primary_has_matching_bom:
                    continue
                if not _looks_like_utf16(sample, item.id):
                    continue
                if _quick_sample_valid(sample, item.id):
                    alternate_candidates.append(item.id)

            valid_alternates: list[str] = []
            first_alternate_scanner: _TextScanner | None = None
            first_alternate_digest: str | None = None
            for candidate in alternate_candidates:
                handle.seek(0)
                cand_hasher = hashlib.sha256()
                cand_scanner = _scan_handle(
                    handle,
                    candidate,
                    cutoff=snapshot_limit,
                    chunk_size=chunk_size,
                    cancel_check=cancel_check,
                    source_hasher=cand_hasher,
                )
                if cand_scanner.invalid_bytes == 0 and cand_scanner.nul_count == 0:
                    valid_alternates.append(candidate)
                    if canonical_requested is None and first_alternate_scanner is None:
                        first_alternate_scanner = cand_scanner
                        first_alternate_digest = cand_scanner.input_sha256
                    if canonical_requested is not None:
                        # 错选编码时列出全部合法候选（供切换选择）。
                        continue
                    # 自动模式下找到第一个完整合法编码即可直接打开。
                    break

            if valid_alternates:
                if canonical_requested is None:
                    alt = valid_alternates[0]
                    alt_snapshot = _snapshot_from_stat(
                        path,
                        stat_result,
                        first_alternate_scanner.input_bytes
                        if first_alternate_scanner
                        else stat_result.st_size,
                        first_alternate_digest or digest,
                    )
                    result = base_result(
                        "valid",
                        alt,
                        encodingSource="detected",
                        confidence=None if first_alternate_scanner is None else 0.8,
                        policyId=None,
                        reason="alternate_encoding_valid",
                        snapshot=alt_snapshot,
                    )
                    if first_alternate_scanner is not None:
                        result.update(
                            {
                                "invalidBytes": 0,
                                "nulCount": 0,
                                "maxInvalidSpan": 0,
                                "samples": [],
                                "preview": first_alternate_scanner.preview(),
                                "previewTruncated": bool(first_alternate_scanner.preview_truncated),
                                "metrics": first_alternate_scanner.metrics(),
                            }
                        )
                    return remember(result)
                candidate_objects = [
                    {
                        "id": cid,
                        "label": get_encoding_info(cid).label,
                    }
                    for cid in valid_alternates
                ]
                return remember(
                    base_result(
                        "encoding_mismatch",
                        primary,
                        convertible=False,
                        candidateEncodings=candidate_objects,
                        alternateEncodings=list(valid_alternates),
                        recommendedEncoding=valid_alternates[0],
                        reason="selected_encoding_invalid_but_other_encoding_valid",
                    )
                )

            is_binary, reason = _classify_binary(scanner, sample)
            if is_binary:
                return remember(
                    base_result(
                        "binary",
                        primary,
                        convertible=False,
                        reason=reason,
                    )
                )

            return remember(
                base_result(
                    "invalid_text",
                    primary,
                    convertible=True,
                    policies=[
                        {
                            "id": policy.id,
                            "label": policy.label,
                            "description": policy.description,
                            "lossy": policy.lossy,
                        }
                        for policy in POLICIES.values()
                    ],
                    policyId=DEFAULT_POLICY_ID,
                    reason=(
                        "invalid_bytes_and_nul"
                        if scanner.invalid_bytes and scanner.nul_count
                        else "nul_characters"
                        if scanner.nul_count
                        else "invalid_byte_sequences"
                    ),
                )
            )


# ---------------------------------------------------------------------------
# 转换与受管快照发布
# ---------------------------------------------------------------------------


def conversion_record_for(derived_path: str) -> dict | None:
    """按副作用最小原则读取派生文件旁的转换记录。"""
    record_path = derived_path + ".json"
    if not os.path.isfile(record_path):
        return None
    try:
        with open(record_path, "r", encoding="utf-8") as handle:
            record = json.load(handle)
    except (OSError, ValueError):
        return None
    if not isinstance(record, dict):
        return None
    if record.get("schemaVersion") != CONVERSION_SCHEMA_VERSION:
        return None
    if os.path.abspath(str(record.get("outputPath", ""))) != os.path.abspath(derived_path):
        return None
    return record


def _published_metadata(record: dict) -> dict:
    source_path = str(record.get("sourcePath", ""))
    return {
        "isConverted": True,
        "convertedFrom": {
            "sourcePath": source_path,
            "sourceName": os.path.basename(source_path),
            "encoding": record.get("encoding"),
            "policyId": record.get("policyId"),
            "convertedAt": record.get("createdAt"),
            "sourceSha256": (record.get("sourceSnapshot") or {}).get("sha256"),
            "outputSha256": record.get("outputSha256"),
            "replacements": record.get("replacements", {}),
            "recordPath": str(record.get("recordPath", "")),
        },
    }


def converted_metadata_for(derived_path: str) -> dict | None:
    record = conversion_record_for(derived_path)
    return _published_metadata(record) if record is not None else None


def remove_conversion_artifacts(record: dict) -> None:
    """取消竞态下撤销已发布的派生文件与记录（best effort）。"""
    for key in ("recordPath", "outputPath"):
        path = record.get(key)
        if isinstance(path, str) and path:
            try:
                os.remove(path)
            except OSError:
                pass


def _cleanup_orphans(
    directory: str,
    max_age_seconds: float = 24 * 3600,
    *,
    startup: bool = False,
) -> None:
    """清理崩溃遗留的隐藏临时文件与无记录的派生文件；best effort。

    运行中调用只清理超过阈值年龄的文件，避免误删并发转换的临时文件；
    启动清理（startup=True）可立即移除全部遗留临时/孤立文件。
    """
    try:
        now = time.time()
        for name in os.listdir(directory):
            full = os.path.join(directory, name)
            if name.startswith(".tmp-"):
                try:
                    if startup or now - os.path.getmtime(full) > 60:
                        os.remove(full)
                except OSError:
                    pass
            elif name.startswith("converted-") and name.endswith(".log"):
                record = os.path.join(directory, name + ".json")
                if not os.path.isfile(record):
                    try:
                        if startup or now - os.path.getmtime(full) > max_age_seconds:
                            os.remove(full)
                    except OSError:
                        pass
            elif name.startswith("converted-") and name.endswith(".log.json"):
                derived = os.path.join(directory, name[:-5])
                if not os.path.isfile(derived):
                    try:
                        if startup or now - os.path.getmtime(full) > max_age_seconds:
                            os.remove(full)
                    except OSError:
                        pass
    except OSError:
        pass


def _verify_derived_output(path: str) -> str:
    with open(path, "rb") as handle:
        if handle.read(3) == b"\xef\xbb\xbf":
            raise ConversionOutputInvalid("converted output must not contain BOM")
        handle.seek(0)
        scanner = _scan_handle(handle, "utf-8")
    if scanner.invalid_bytes or scanner.nul_count:
        raise ConversionOutputInvalid("converted output is not strict UTF-8 without NUL")
    return scanner.input_sha256


def convert_log_file_snapshot(
    source_path: str,
    snapshot: dict,
    encoding: str | None,
    policy_id: str,
    output_dir: str,
    *,
    chunk_size: int = _COPY_CHUNK_BYTES,
    progress_cb: Callable[[int, int], None] | None = None,
    cancel_check: Callable[[], bool] | None = None,
) -> dict:
    """将已确认快照转换成新的合法 UTF-8 文本并原子发布记录。"""
    if policy_id not in POLICIES:
        raise ValueError(f"Unsupported conversion policy: {policy_id!r}")
    canonical = normalize_encoding(encoding or "utf-8")
    if canonical is None:
        raise ValueError(f"Unsupported encoding: {encoding!r}")
    if not isinstance(snapshot, dict):
        raise ValueError("snapshot is required")
    try:
        expected_cutoff = int(snapshot["cutoffByte"])
        expected_sha = str(snapshot["sha256"])
    except (KeyError, TypeError, ValueError) as exc:
        raise ValueError("snapshot must contain cutoffByte and sha256") from exc
    if expected_cutoff < 0 or len(expected_sha) != 64:
        raise ValueError("invalid snapshot")

    path = os.path.abspath(os.path.realpath(source_path))
    with open(path, "rb") as source:
        current = os.fstat(source.fileno())
        if snapshot.get("inode") is not None and int(snapshot["inode"]) != int(current.st_ino):
            raise ConversionSourceChanged("source inode changed since confirmation")
        if snapshot.get("device") is not None and int(snapshot["device"]) != int(current.st_dev):
            raise ConversionSourceChanged("source device changed since confirmation")
        if current.st_size < expected_cutoff:
            raise ConversionSourceChanged("source was truncated since confirmation")

        _managed_dir_ready(output_dir)
        _cleanup_orphans(output_dir)
        token = uuid.uuid4().hex[:12]
        final_name = f"converted-{int(time.time())}-{token}.log"
        final_path = os.path.join(output_dir, final_name)
        record_path = final_path + ".json"
        tmp_path = os.path.join(output_dir, f".tmp-{token}.log")
        tmp_record = os.path.join(output_dir, f".tmp-{token}.json")
        out_hasher = hashlib.sha256()
        written = False
        try:
            fd = os.open(
                tmp_path,
                os.O_WRONLY | os.O_CREAT | os.O_EXCL | _O_BINARY,
                _MANAGED_FILE_MODE,
            )
            with os.fdopen(fd, "wb") as out:
                scanner = _scan_handle(
                    source,
                    canonical,
                    cutoff=expected_cutoff,
                    chunk_size=chunk_size,
                    output=out,
                    progress_cb=progress_cb,
                    cancel_check=cancel_check,
                    output_hasher=out_hasher,
                )
                if scanner.input_bytes != expected_cutoff or scanner.input_sha256 != expected_sha:
                    raise ConversionSourceChanged(
                        "source content changed since confirmation"
                    )
                out.flush()
                os.fsync(out.fileno())
            # 路径若在读取期间被轮转/替换，也拒绝发布。
            try:
                after = os.stat(path)
            except OSError as exc:
                raise ConversionSourceChanged("source disappeared during conversion") from exc
            if int(after.st_ino) != int(current.st_ino) or int(after.st_dev) != int(current.st_dev):
                raise ConversionSourceChanged("source was replaced during conversion")
            verified_hash = _verify_derived_output(tmp_path)
            if verified_hash != scanner.output_sha256:
                raise ConversionOutputInvalid("converted output hash mismatch")
            if cancel_check is not None and cancel_check():
                raise ConversionCancelled()
            os.replace(tmp_path, final_path)
            written = True
            if cancel_check is not None and cancel_check():
                raise ConversionCancelled()
            created_at = int(time.time() * 1000)
            record = {
                "schemaVersion": CONVERSION_SCHEMA_VERSION,
                "sourcePath": path,
                "sourceSnapshot": {
                    **snapshot,
                    "cutoffByte": expected_cutoff,
                    "sha256": expected_sha,
                },
                "encoding": canonical,
                "policyId": policy_id,
                "inputBytes": scanner.input_bytes,
                "outputBytes": scanner.output_bytes,
                "outputSha256": scanner.output_sha256,
                "replacements": {
                    "invalidBytes": scanner.invalid_bytes,
                    "nulCount": scanner.nul_count,
                    "total": scanner.invalid_bytes + scanner.nul_count,
                },
                "createdAt": created_at,
                "outputPath": final_path,
                "recordPath": record_path,
                "outputFile": os.path.basename(final_path),
            }
            fd = os.open(
                tmp_record,
                os.O_WRONLY | os.O_CREAT | os.O_EXCL | _O_BINARY,
                _MANAGED_FILE_MODE,
            )
            with os.fdopen(fd, "w", encoding="utf-8") as handle:
                json.dump(record, handle, ensure_ascii=False, indent=2)
                handle.flush()
                os.fsync(handle.fileno())
            if cancel_check is not None and cancel_check():
                raise ConversionCancelled()
            os.replace(tmp_record, record_path)
            return record
        except Exception:
            for leftover in (tmp_path, tmp_record):
                try:
                    if os.path.exists(leftover):
                        os.remove(leftover)
                except OSError:
                    pass
            if written:
                for leftover in (final_path, record_path):
                    try:
                        if os.path.exists(leftover):
                            os.remove(leftover)
                    except OSError:
                        pass
            raise


class ConversionOperationService:
    """有界后台转换操作：提交、进度、结果查询、取消与失败清理。"""

    def __init__(self, max_workers: int = 2, max_pending: int = 8):
        from concurrent.futures import ThreadPoolExecutor

        self._executor = ThreadPoolExecutor(max_workers=max_workers, thread_name_prefix="loglayer-convert")
        self._lock = threading.RLock()
        self._operations: dict[str, dict] = {}
        self._futures: dict[str, object] = {}
        self._cancel_events: dict[str, threading.Event] = {}
        self._max_pending = max_pending

    def submit(
        self,
        source_path: str,
        snapshot: dict,
        encoding: str | None,
        policy_id: str,
        output_dir: str,
        *,
        file_id: str = "",
        progress_callback: Callable[[str, str, float], None] | None = None,
        chunk_size: int = _COPY_CHUNK_BYTES,
    ) -> dict:
        with self._lock:
            active = sum(
                1
                for op in self._operations.values()
                if op.get("status") in {"queued", "running"}
            )
            if active >= self._max_pending:
                raise RuntimeError("conversion queue is full")
            op_id = f"conv-{uuid.uuid4().hex[:16]}"
            cancel_event = threading.Event()
            operation = {
                "operationId": op_id,
                "status": "queued",
                "progress": 0.0,
                "fileId": file_id,
                "createdAt": int(time.time() * 1000),
                "sourcePath": source_path,
                "encoding": encoding,
                "policyId": policy_id,
                "result": None,
                "error": None,
                "code": None,
            }
            self._operations[op_id] = operation
            self._cancel_events[op_id] = cancel_event
            self._futures[op_id] = self._executor.submit(
                self._run,
                op_id,
                source_path,
                snapshot,
                encoding,
                policy_id,
                output_dir,
                file_id,
                cancel_event,
                progress_callback,
                chunk_size,
            )
            return dict(operation)

    def _run(
        self,
        op_id: str,
        source_path: str,
        snapshot: dict,
        encoding: str | None,
        policy_id: str,
        output_dir: str,
        file_id: str,
        cancel_event: threading.Event,
        progress_callback,
        chunk_size,
    ) -> None:
        total = max(1, int(snapshot.get("cutoffByte", 0) or 0))

        def progress(done: int, _limit: int | None = None) -> None:
            if cancel_event.is_set():
                raise ConversionCancelled()
            fraction = min(0.95, done / total * 0.95)
            with self._lock:
                operation = self._operations.get(op_id)
                if operation is not None:
                    operation["status"] = "running"
                    operation["progress"] = fraction
            if progress_callback is not None:
                try:
                    progress_callback(op_id, "convert", fraction)
                except Exception:
                    pass

        with self._lock:
            if self._operations.get(op_id, {}).get("status") == "cancelled":
                return
            self._operations[op_id]["status"] = "running"
        try:
            record = convert_log_file_snapshot(
                source_path,
                snapshot,
                encoding,
                policy_id,
                output_dir,
                chunk_size=chunk_size,
                progress_cb=progress,
                cancel_check=cancel_event.is_set,
            )
            cancelled_during_publish = False
            with self._lock:
                operation = self._operations[op_id]
                if cancel_event.is_set() or operation.get("status") == "cancelled":
                    operation["status"] = "cancelled"
                    operation["code"] = "conversion_cancelled"
                    operation["error"] = "conversion cancelled"
                    operation["result"] = None
                    cancelled_during_publish = True
                else:
                    operation["status"] = "succeeded"
                    operation["progress"] = 1.0
                    operation["result"] = {
                        "ok": True,
                        **record,
                        "metadata": _published_metadata(record),
                    }
            if cancelled_during_publish:
                # 取消与外层发布收尾竞态：撤销刚发布的派生文件与记录。
                remove_conversion_artifacts(record)
                return
            if progress_callback is not None:
                try:
                    progress_callback(op_id, "convert", 1.0)
                except Exception:
                    pass
        except ConversionCancelled:
            with self._lock:
                operation = self._operations[op_id]
                operation["status"] = "cancelled"
                operation["code"] = "conversion_cancelled"
                operation["error"] = "conversion cancelled"
        except ConversionSourceChanged as exc:
            with self._lock:
                operation = self._operations[op_id]
                operation["status"] = "failed"
                operation["code"] = "source_changed"
                operation["error"] = str(exc)
        except ConversionOutputInvalid as exc:
            with self._lock:
                operation = self._operations[op_id]
                operation["status"] = "failed"
                operation["code"] = "output_invalid"
                operation["error"] = str(exc)
        except Exception as exc:  # noqa: BLE001 - 操作状态必须收敛为可查询失败
            with self._lock:
                operation = self._operations[op_id]
                operation["status"] = "failed"
                operation["code"] = "conversion_failed"
                operation["error"] = str(exc)

    def get(self, op_id: str) -> dict | None:
        with self._lock:
            operation = self._operations.get(op_id)
            return dict(operation) if operation is not None else None

    def cancel(self, op_id: str) -> dict | None:
        with self._lock:
            operation = self._operations.get(op_id)
            if operation is None:
                return None
            if operation["status"] in {"queued", "running"}:
                if op_id in self._cancel_events:
                    self._cancel_events[op_id].set()
                operation["status"] = "cancelled"
                operation["code"] = "conversion_cancelled"
                operation["error"] = "conversion cancelled"
            return dict(operation)

    def shutdown(self) -> None:
        self._executor.shutdown(wait=False, cancel_futures=True)

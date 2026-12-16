"""compressed-log-reading 单元验收测试。

覆盖 .gz 识别、解压缓存复用/失效/清理、损坏文件报错与目录列表收录。
"""

from __future__ import annotations

import gzip
import os
import time
from pathlib import Path

import pytest

from loglayer.bridge.utils import get_log_files_recursive
from loglayer.compressed import is_gzip_path, materialize_gzip


def _write_gz(path: Path, data: bytes) -> None:
    with gzip.open(path, "wb") as handle:
        handle.write(data)


def test_is_gzip_path_case_insensitive():
    assert is_gzip_path("app.log.gz") is True
    assert is_gzip_path("/tmp/APP.LOG.GZ") is True
    assert is_gzip_path("app.log") is False
    assert is_gzip_path("app.gz.tmp") is False


def test_materialize_gzip_decompresses_into_workspace_cache(tmp_path):
    source = tmp_path / "app.log.gz"
    _write_gz(source, "alpha\nbeta\n中文\n".encode("utf-8"))
    workspace = tmp_path / "ws"
    workspace.mkdir()

    target = materialize_gzip(str(source), str(workspace))

    target_path = Path(target)
    assert target_path.is_file()
    assert target_path.read_bytes() == "alpha\nbeta\n中文\n".encode("utf-8")
    assert target_path.parent == workspace / ".loglayer" / "decompressed"
    assert target_path.name.endswith(".log")

    first_mtime = target_path.stat().st_mtime_ns
    again = materialize_gzip(str(source), str(workspace))
    assert again == target
    assert target_path.stat().st_mtime_ns == first_mtime


def test_materialize_gzip_invalidates_cache_when_source_changes(tmp_path):
    source = tmp_path / "app.log.gz"
    _write_gz(source, b"one\n")
    workspace = tmp_path / "ws"
    workspace.mkdir()
    first = materialize_gzip(str(source), str(workspace))

    _write_gz(source, b"one\ntwo\n")
    future = time.time() + 5
    os.utime(source, (future, future))
    second = materialize_gzip(str(source), str(workspace))

    assert second != first
    assert Path(second).read_text(encoding="utf-8") == "one\ntwo\n"
    assert not Path(first).exists()
    assert Path(second).parent == Path(first).parent


def test_materialize_gzip_rejects_corrupt_file(tmp_path):
    source = tmp_path / "bad.log.gz"
    source.write_bytes(b"not a gzip payload")
    workspace = tmp_path / "ws"
    workspace.mkdir()

    with pytest.raises((OSError, EOFError)):
        materialize_gzip(str(source), str(workspace))

    cache_dir = workspace / ".loglayer" / "decompressed"
    leftovers = list(cache_dir.glob("*.log")) if cache_dir.exists() else []
    assert leftovers == []


def test_materialize_gzip_falls_back_to_temp_when_workspace_unavailable(tmp_path):
    source = tmp_path / "app.log.gz"
    _write_gz(source, b"fallback\n")
    fake_workspace = tmp_path / "not-a-dir"
    fake_workspace.write_text("x", encoding="utf-8")

    target = materialize_gzip(str(source), str(fake_workspace))
    try:
        assert Path(target).read_text(encoding="utf-8") == "fallback\n"
    finally:
        try:
            os.remove(target)
        except OSError:
            pass


def test_get_log_files_recursive_includes_gz(tmp_path):
    _write_gz(tmp_path / "app.log.gz", b"x\n")
    (tmp_path / "plain.log").write_text("y\n", encoding="utf-8")
    inner = tmp_path / ".loglayer"
    inner.mkdir()
    _write_gz(inner / "cache.log.gz", b"z\n")

    names = {item["name"] for item in get_log_files_recursive(str(tmp_path))}

    assert "app.log.gz" in names
    assert "plain.log" in names
    assert "cache.log.gz" not in names

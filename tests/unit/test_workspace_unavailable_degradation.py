"""工作区持久化不可写时的降级打开验收测试。

对应 spec: workspace-persistence → "工作区不可写时降级打开文件"。
"""

import json
import os
import threading
import time

import pytest

import loglayer.bridge.file_bridge as file_bridge_mod
from loglayer.bridge import FileBridge


def _wait_until(predicate, timeout=10):
    deadline = time.time() + timeout
    while time.time() < deadline:
        if predicate():
            return True
        time.sleep(0.05)
    return False


def _open_and_wait(bridge, file_id, path, timeout=10):
    loaded = threading.Event()
    payload = {}

    def on_loaded(fid, raw):
        if fid == file_id:
            payload["info"] = json.loads(raw)
            loaded.set()

    bridge.fileLoaded.connect(on_loaded)
    try:
        assert bridge.open_file(file_id, str(path)) is True
        assert loaded.wait(timeout), "索引完成后应发出 fileLoaded"
        return payload["info"]
    finally:
        bridge.fileLoaded.disconnect(on_loaded)


def test_unwritable_loglayer_file_still_opens_and_indexes(tmp_path):
    """`.loglayer` 被普通文件占用（mkdir 失败，跨平台）时仍可打开并索引日志。"""
    ws = tmp_path / "ws"
    ws.mkdir()
    loglayer = ws / ".loglayer"
    loglayer.write_text("occupied", encoding="utf-8")
    log = ws / "app.log"
    log.write_text("line0\nline1\nline2\n", encoding="utf-8")

    bridge = FileBridge()
    try:
        info = _open_and_wait(bridge, "ro", log)
        assert info["lineCount"] == 3
        assert list(bridge._sessions["ro"].line_offsets) == [0, 6, 12]
        assert bridge._cache is None
        assert bridge._get_workspace_store() is None
        # 降级期间读取/写入 API 安全返回默认值
        assert bridge.get_workspace_state("layout") == ""
        assert bridge.get_workspace_files() == []
        assert bridge.set_workspace_state(str(ws), "layout", "L") is False
        assert bridge.set_workspace_files(str(ws), [{"path": str(log)}]) is False
        assert bridge.get_cache_config() == {"cacheSizeMB": 2048, "totalBytes": 0, "fileCount": 0}
        assert bridge.clear_cache() is True
        assert bridge.set_cache_size_mb(64) is True
    finally:
        bridge.close_file("ro")


@pytest.mark.skipif(
    os.name == "nt" or not hasattr(os, "geteuid") or os.geteuid() == 0,
    reason="需要 POSIX 非 root 用户验证只读目录权限",
)
def test_readonly_workspace_dir_still_opens(tmp_path):
    ws = tmp_path / "readonly"
    ws.mkdir()
    log = ws / "app.log"
    log.write_text("alpha\nbeta\n", encoding="utf-8")
    ws.chmod(0o555)
    bridge = FileBridge()
    try:
        info = _open_and_wait(bridge, "ro-posix", log)
        assert info["lineCount"] == 2
        assert bridge._cache is None
        assert bridge._get_workspace_store() is None
    finally:
        bridge.close_file("ro-posix")
        ws.chmod(0o755)


def test_unavailable_workspace_init_not_retried_and_recovers_on_switch(tmp_path, monkeypatch):
    ws_bad = tmp_path / "bad"
    ws_bad.mkdir()
    (ws_bad / ".loglayer").write_text("occupied", encoding="utf-8")
    log1 = ws_bad / "a.log"
    log1.write_text("a1\na2\n", encoding="utf-8")
    log2 = ws_bad / "b.log"
    log2.write_text("b1\n", encoding="utf-8")

    ws_good = tmp_path / "good"
    ws_good.mkdir()

    cache_calls = {"n": 0}
    store_calls = {"n": 0}
    real_cache = file_bridge_mod.SqliteMetadataCache
    real_store = file_bridge_mod.WorkspaceStore

    class CountingCache(real_cache):
        def __init__(self, *args, **kwargs):
            cache_calls["n"] += 1
            super().__init__(*args, **kwargs)

    class CountingStore(real_store):
        def __init__(self, *args, **kwargs):
            store_calls["n"] += 1
            super().__init__(*args, **kwargs)

    monkeypatch.setattr(file_bridge_mod, "SqliteMetadataCache", CountingCache)
    monkeypatch.setattr(file_bridge_mod, "WorkspaceStore", CountingStore)

    bridge = FileBridge()
    try:
        _open_and_wait(bridge, "f1", log1)
        first_cache, first_store = cache_calls["n"], store_calls["n"]
        assert first_cache >= 1 and first_store >= 1
        assert bridge._cache is None

        _open_and_wait(bridge, "f2", log2)
        bridge.get_cache_config()
        bridge.get_workspace_files()

        assert cache_calls["n"] == first_cache, "不可用工作区不应反复重试缓存初始化"
        assert store_calls["n"] == first_store, "不可用工作区不应反复重试存储初始化"

        # 切换到可写工作区后恢复持久化
        bridge.set_workspace_dir(str(ws_good))
        assert bridge._cache is not None
        assert os.path.dirname(str(bridge._cache.db_path)) == str(ws_good / ".loglayer")
        assert bridge._get_workspace_store() is not None
        assert bridge.set_workspace_state(str(ws_good), "layout", "L") is True
        assert bridge.get_workspace_state("layout") == "L"
        assert bridge.set_workspace_files(
            str(ws_good), [{"path": str(log1), "name": "a.log"}]
        ) is True
        assert [f["name"] for f in bridge.get_workspace_files()] == ["a.log"]
    finally:
        bridge.close_file("f1")
        bridge.close_file("f2")


def test_cache_init_failure_keeps_workspace_store(tmp_path, monkeypatch):
    ws = tmp_path / "ws"
    ws.mkdir()
    log = ws / "app.log"
    log.write_text("one\ntwo\n", encoding="utf-8")

    real_cache = file_bridge_mod.SqliteMetadataCache

    class FailingCache(real_cache):
        def __init__(self, *_args, **_kwargs):
            raise PermissionError("cache denied")

    monkeypatch.setattr(file_bridge_mod, "SqliteMetadataCache", FailingCache)
    bridge = FileBridge()
    try:
        info = _open_and_wait(bridge, "cache-fail", log)
        assert info["lineCount"] == 2
        assert bridge._cache is None
        assert bridge._get_workspace_store() is not None
        assert bridge.set_workspace_state(str(ws), "layout", "L") is True
        assert bridge.get_workspace_state("layout") == "L"
    finally:
        bridge.close_file("cache-fail")


def test_workspace_store_failure_keeps_cache(tmp_path, monkeypatch):
    ws = tmp_path / "ws"
    ws.mkdir()
    log = ws / "app.log"
    log.write_text("one\ntwo\n", encoding="utf-8")

    real_store = file_bridge_mod.WorkspaceStore

    class FailingStore(real_store):
        def __init__(self, *_args, **_kwargs):
            raise PermissionError("workspace denied")

    monkeypatch.setattr(file_bridge_mod, "WorkspaceStore", FailingStore)
    bridge = FileBridge()
    try:
        info = _open_and_wait(bridge, "store-fail", log)
        assert info["lineCount"] == 2
        assert bridge._cache is not None
        assert bridge._get_workspace_store() is None
        assert bridge.get_workspace_state("layout") == ""
        assert bridge.set_workspace_state(str(ws), "layout", "L") is False
        assert _wait_until(lambda: len(bridge._cache.get_entries()) == 1), "缓存仍应写入"
    finally:
        bridge.close_file("store-fail")

"""SQLite 存储损坏恢复验收测试。"""

import sqlite3
import threading

import pytest

from loglayer.bridge import FileBridge
from loglayer.metadata_cache import SqliteMetadataCache
from loglayer.workspace_store import WorkspaceStore


def test_corrupt_workspace_db_is_quarantined_and_recreated(tmp_path):
    loglayer = tmp_path / ".loglayer"
    loglayer.mkdir()
    db_path = loglayer / "workspace.db"
    db_path.write_bytes(b"not a sqlite database")

    store = WorkspaceStore(tmp_path)
    try:
        assert store.put("layout", '{"grid": 1}') is True
        assert store.get("layout") == '{"grid": 1}'
    finally:
        store.close()

    assert db_path.exists()
    corrupted = list(loglayer.glob("workspace.db.corrupt-*"))
    assert len(corrupted) == 1
    assert corrupted[0].read_bytes() == b"not a sqlite database"


def test_corrupt_cache_db_is_quarantined_and_recreated(tmp_path):
    db_path = tmp_path / "cache.db"
    db_path.write_bytes(b"not a sqlite database")

    cache = SqliteMetadataCache(str(db_path))
    try:
        assert cache.get_entries() == []
        assert cache.db_path == db_path
    finally:
        cache.close()

    assert db_path.exists()
    corrupted = list(tmp_path.glob("cache.db.corrupt-*"))
    assert len(corrupted) == 1
    assert corrupted[0].read_bytes() == b"not a sqlite database"


def test_file_bridge_recovers_when_both_databases_are_corrupt(tmp_path):
    workspace = tmp_path / "ws"
    loglayer = workspace / ".loglayer"
    loglayer.mkdir(parents=True)
    (loglayer / "workspace.db").write_bytes(b"bad workspace")
    (loglayer / "cache.db").write_bytes(b"bad cache")
    log_path = workspace / "app.log"
    log_path.write_text("one\ntwo\n", encoding="utf-8")

    bridge = FileBridge()
    loaded = threading.Event()
    bridge.fileLoaded.connect(lambda *_: loaded.set())
    try:
        assert bridge.open_file("corrupt", str(log_path)) is True
        assert loaded.wait(5)
        session = bridge._sessions["corrupt"]
        worker = session.workers.get("indexing")
        if worker:
            worker.wait(5)
        assert len(session.line_offsets) == 2
        assert list(loglayer.glob("workspace.db.corrupt-*"))
        assert list(loglayer.glob("cache.db.corrupt-*"))
    finally:
        bridge.close_file("corrupt")


def test_valid_databases_are_not_quarantined(tmp_path):
    loglayer = tmp_path / ".loglayer"
    store = WorkspaceStore(tmp_path)
    store.put("layout", "L")
    store.close()

    store = WorkspaceStore(tmp_path)
    try:
        assert store.get("layout") == "L"
    finally:
        store.close()

    cache = SqliteMetadataCache(str(loglayer / "cache.db"))
    cache.close()
    cache = SqliteMetadataCache(str(loglayer / "cache.db"))
    cache.close()

    assert list(loglayer.glob("*.corrupt-*")) == []


def test_locked_workspace_database_is_not_quarantined(tmp_path, monkeypatch):
    loglayer = tmp_path / ".loglayer"
    store = WorkspaceStore(tmp_path)
    store.put("layout", "keep")
    store.close()
    db_path = loglayer / "workspace.db"
    assert db_path.exists()

    def locked(*_args, **_kwargs):
        raise sqlite3.OperationalError("database is locked")

    monkeypatch.setattr(sqlite3, "connect", locked)
    with pytest.raises(sqlite3.OperationalError, match="database is locked"):
        WorkspaceStore(tmp_path)

    assert db_path.exists()
    assert list(loglayer.glob("workspace.db.corrupt-*")) == []


def test_permission_error_cache_is_not_quarantined(tmp_path, monkeypatch):
    db_path = tmp_path / "cache.db"
    cache = SqliteMetadataCache(str(db_path))
    cache.close()

    def denied(*_args, **_kwargs):
        raise sqlite3.OperationalError("unable to open database file")

    monkeypatch.setattr(sqlite3, "connect", denied)
    with pytest.raises(sqlite3.OperationalError, match="unable to open"):
        SqliteMetadataCache(str(db_path))

    assert db_path.exists()
    assert list(tmp_path.glob("cache.db.corrupt-*")) == []

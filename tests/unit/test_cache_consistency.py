"""行偏移索引缓存一致性验收测试。"""

import json
import threading
from array import array

from loglayer.bridge import FileBridge
from loglayer.cache_store import CacheStore
from loglayer.metadata_cache import CachedFileIndex, SqliteMetadataCache


def _open_and_wait(bridge, path, file_id="cache"):
    loaded = threading.Event()
    bridge.fileLoaded.connect(lambda *_: loaded.set())
    assert bridge.open_file(file_id, str(path)), "open_file 失败"
    assert loaded.wait(10), "fileLoaded 超时"
    session = bridge._sessions[file_id]
    worker = session.workers.get("indexing")
    if worker:
        worker.wait(10)
    return session


def _read_contents(bridge, file_id, count):
    rows = json.loads(bridge.read_processed_lines(file_id, 0, count))
    return [row["content"].strip() for row in rows]


def test_delayed_background_cache_write_does_not_tag_old_offsets_with_new_file(tmp_path):
    path = tmp_path / "race.log"
    path.write_bytes(b"first\n")

    bridge = FileBridge()
    captured = []
    original_write = bridge._write_cache

    def capture_write(*args, **kwargs):
        captured.append((args, kwargs))

    bridge._write_cache = capture_write
    try:
        session = _open_and_wait(bridge, path)
        assert len(session.line_offsets) == 1
        assert captured, "索引完成后应提交后台缓存写入"

        # 模拟后台线程延迟：追加发生在写缓存之前
        with path.open("ab") as writer:
            writer.write(b"second\n")

        args, kwargs = captured[0]
        original_write(*args, **kwargs)
        bridge.close_file("cache")

        reopened = _open_and_wait(bridge, path)
        assert len(reopened.line_offsets) == 2
        assert _read_contents(bridge, "cache", 3) == ["first", "second"]
    finally:
        bridge.close_file("cache")


def test_memory_cache_rejects_same_size_rewrite(tmp_path):
    path = tmp_path / "same-size.log"
    path.write_bytes(b"aaa\n")

    bridge = FileBridge()
    try:
        first = _open_and_wait(bridge, path)
        assert len(first.line_offsets) == 1
        bridge.close_file("cache")

        # 同大小内容改写：仅靠大小校验会命中旧偏移
        path.write_bytes(b"a\nb\n")

        reopened = _open_and_wait(bridge, path)
        assert len(reopened.line_offsets) == 2
        assert _read_contents(bridge, "cache", 3) == ["a", "b"]
    finally:
        bridge.close_file("cache")


def test_sqlite_cache_rejects_same_size_rewrite(tmp_path):
    path = tmp_path / "sqlite.log"
    path.write_bytes(b"aaa\n")
    cache = SqliteMetadataCache(tmp_path / "cache.db")
    try:
        old_hash = cache.compute_file_hash(str(path))
        cache.put(
            str(path),
            CachedFileIndex(
                file_hash=old_hash,
                line_count=1,
                offsets_blob=SqliteMetadataCache.serialize_offsets([0]),
                file_size=4,
            ),
        )
        assert cache.get(str(path)) is not None

        path.write_bytes(b"a\nb\n")  # 同大小、不同行数
        assert cache.get(str(path)) is None
        assert cache.get_offsets(str(path)) is None
    finally:
        cache.close()


def test_unchanged_file_still_hits_cache(tmp_path):
    path = tmp_path / "stable.log"
    path.write_text("one\ntwo\n", encoding="utf-8")

    bridge = FileBridge()
    try:
        first = _open_and_wait(bridge, path)
        assert len(first.line_offsets) == 2
        bridge.close_file("cache")

        reopened = _open_and_wait(bridge, path)
        assert getattr(reopened, "from_cache", False) is True
        assert len(reopened.line_offsets) == 2
        assert _read_contents(bridge, "cache", 3) == ["one", "two"]
    finally:
        bridge.close_file("cache")


def test_pipeline_and_search_cache_entries_bind_snapshot_hash(tmp_path):
    path = tmp_path / "derived.log"
    path.write_bytes(b"first\n")
    cache = SqliteMetadataCache(tmp_path / "cache.db")
    store = CacheStore(cache)
    try:
        snapshot_hash = cache.compute_file_hash(str(path))
        with path.open("ab") as writer:
            writer.write(b"second\n")

        # 模拟管线结束写缓存时文件已变化：必须绑定旧快照 hash，下次读取即失效
        store.put_pipeline(
            str(path), "layers", array("I", [0]), file_hash=snapshot_hash
        )
        store.put_search(str(path), "query", array("I", [0]), file_hash=snapshot_hash)
        assert store.get_pipeline(str(path), "layers") == (False, None)
        assert store.get_search(str(path), "query") == (False, None)
    finally:
        cache.close()

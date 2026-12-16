import json
import threading

import pytest
from fastapi.testclient import TestClient

from loglayer import cli as main
from loglayer.bridge import file_bridge


@pytest.fixture
def watched_file(bridge, tmp_path, monkeypatch):
    path = tmp_path / "watch.log"
    path.write_bytes(b"first\n")
    indexed = threading.Event()
    def callback(*_):
        indexed.set()
    bridge.fileLoaded.connect(callback)
    monkeypatch.setattr(main, "bridge", bridge)
    try:
        assert bridge.open_file("watch", str(path))
        assert indexed.wait(5)
        worker = bridge._sessions["watch"].workers.get("indexing")
        if worker:
            worker.wait(5)
        yield TestClient(main.app), path
    finally:
        bridge.fileLoaded.disconnect(callback)
        bridge.close_file("watch")


def check(client):
    response = client.post("/api/check_file_watch", json={"file_id": "watch"})
    assert response.status_code == 200
    return response.json()


def test_append_reconciles_status_and_readable_rows(bridge, watched_file):
    client, path = watched_file
    published = threading.Event()
    bridge.fileWatchUpdated.connect(lambda _: published.set())
    with path.open("ab") as writer:
        writer.write(b"second\nthird\n")
    check(client)
    assert published.wait(5)
    result = check(client)
    assert (result["state"], result["change"], result["rawLineCount"]) == ("ready", "append", 3)
    assert result["appendedTotal"] == 2
    assert client.get("/api/file_info", params={"file_id": "watch"}).json()["lineCount"] == 3
    assert client.get(
        "/api/read_processed_lines", params={"file_id": "watch", "start_line": 1, "count": 2}
    ).json() == [{"index": 1, "content": "second "}, {"index": 2, "content": "third "}]
    response = client.get("/api/read_processed_lines", params={
        "file_id": "watch", "start_line": 0, "count": 1,
        "session_id": result["sessionId"], "revision": result["revision"] - 1,
    })
    assert response.json() == {"error": "stale_file_view"}


def test_cached_second_session_does_not_inherit_appended_offsets(bridge, watched_file):
    client, path = watched_file
    first = bridge._sessions["watch"]
    bridge._cache.cache_offsets_memory(str(path), first.line_offsets)
    assert bridge.open_file("other", str(path))
    try:
        other = bridge._sessions["other"]
        assert other.from_cache
        finished = threading.Event()
        bridge.fileWatchUpdated.connect(lambda _: finished.set())
        with path.open("ab") as writer:
            writer.write(b"second\n")
        check(client)
        assert finished.wait(5)
        assert len(other.line_offsets) == 1
    finally:
        bridge.close_file("other")


def test_refresh_merges_checks_and_old_session_cannot_publish(bridge, watched_file, monkeypatch):
    client, _ = watched_file
    started = threading.Event()
    release = threading.Event()
    build = file_bridge.build_watch_candidate
    calls = []
    notifications = []
    bridge.fileWatchUpdated.connect(notifications.append)

    def blocked(*args):
        calls.append(args)
        started.set()
        assert release.wait(5)
        return build(*args)

    monkeypatch.setattr(file_bridge, "build_watch_candidate", blocked)
    try:
        assert check(client)["state"] == "updating"
        assert started.wait(5)
        old = bridge._sessions["watch"]
        assert check(client)["state"] == "updating"
        future = old.watch_task
        assert len(calls) == 1
        bridge.close_file("watch")
        assert bridge.open_file("watch", old.path)
        assert bridge._sessions["watch"] is not old
    finally:
        release.set()
    future.result(5)
    assert notifications == []


def test_missing_file_recovers_after_rotation(bridge, watched_file, tmp_path, monkeypatch):
    client, path = watched_file
    ready = threading.Event()
    bridge.toggle_bookmark("watch", 0)
    bridge.fileWatchUpdated.connect(lambda _: ready.set())
    original = file_bridge.build_watch_candidate

    def unavailable(*_):
        raise FileNotFoundError

    monkeypatch.setattr(file_bridge, "build_watch_candidate", unavailable)
    check(client)
    assert ready.wait(5)
    ready.clear()
    assert bridge._sessions["watch"].watch_status["state"] == "unavailable"
    monkeypatch.setattr(file_bridge, "build_watch_candidate", original)
    replacement = tmp_path / "replacement.log"
    replacement.write_bytes(b"replacement\nmore\n")
    path.rename(path.with_suffix(".old"))
    replacement.rename(path)
    check(client)
    assert ready.wait(5)
    status = bridge._sessions["watch"].watch_status
    assert (status["state"], status["change"], status["appendedTotal"]) == ("ready", "replace", 0)
    assert json.loads(bridge.get_bookmarks("watch")) == {}
    bridge.close_file("watch")
    assert bridge.open_file("watch", str(path))
    assert json.loads(bridge.get_bookmarks("watch")) == {}


def test_search_filter_refresh_is_atomic(bridge, watched_file):
    client, path = watched_file
    session = bridge._sessions["watch"]
    assert session.use_watch_reader()
    assert bridge.sync_layers("watch", json.dumps([{
        "id": "only-error", "type": "FILTER", "enabled": True,
        "config": {"query": "ERROR", "regex": False, "caseSensitive": True},
    }]), json.dumps({"query": "timeout", "mode": "filter"}))
    if session.watch_task:
        session.watch_task.result(5)
    with path.open("ab") as writer:
        writer.write(b"ERROR timeout\nINFO timeout\nERROR other\n")
    check(client)
    session.watch_task.result(5)
    status = session.watch_status
    assert status["state"] == "ready", status
    assert (status["rawLineCount"], status["lineCount"], status["matchCount"]) == (4, 1, 1)
    assert list(session.visible_indices) == [1]


def test_append_preserves_bookmark_under_filter(bridge, watched_file):
    client, path = watched_file
    session = bridge._sessions["watch"]
    bridge.toggle_bookmark("watch", 0)
    assert session.use_watch_reader()
    assert bridge.search_ripgrep("watch", "first", mode="filter")
    session.watch_task.result(5)
    with path.open("ab") as writer:
        writer.write(b"first again\nhidden\n")
    check(client)
    session.watch_task.result(5)
    assert json.loads(bridge.get_bookmarks("watch")) == {"0": ""}
    assert bridge.physical_to_visual_index("watch", 0) == 0


def test_new_search_discards_inflight_refresh(bridge, watched_file, monkeypatch):
    client, path = watched_file
    session = bridge._sessions["watch"]
    assert session.use_watch_reader()
    entered = threading.Event()
    release = threading.Event()
    committed = threading.Event()
    notifications = []
    original = file_bridge.PipelineWorker.run

    def run(worker):
        if worker.search and worker.search["query"] == "old":
            entered.set()
            assert release.wait(5)
        return original(worker)

    def on_update(status):
        notifications.append(status)
        if status["state"] == "ready":
            committed.set()

    monkeypatch.setattr(file_bridge.PipelineWorker, "run", run)
    bridge.fileWatchUpdated.connect(on_update)
    with path.open("ab") as writer:
        writer.write(b"old\nnew\nnew again\n")
    try:
        assert bridge.search_ripgrep("watch", "old", mode="filter")
        assert entered.wait(5)
        assert check(client)["state"] == "updating"
        assert bridge.search_ripgrep("watch", "new", mode="filter")
    finally:
        release.set()
    assert committed.wait(5)
    assert all(status["matchCount"] != 1 for status in notifications)
    assert list(session.visible_indices) == [2, 3]


def test_analysis_cannot_see_rows_appended_after_candidate_eof(bridge, watched_file, monkeypatch):
    client, path = watched_file
    session = bridge._sessions["watch"]
    session.search_config = {"query": "match", "mode": "filter"}
    with path.open("ab") as writer:
        writer.write(b"match first\n")
    original = file_bridge.build_watch_candidate
    appended = False

    def build(*args):
        nonlocal appended
        candidate = original(*args)
        if not appended:
            appended = True
            with path.open("ab") as writer:
                writer.write(b"match second\n")
        return candidate

    monkeypatch.setattr(file_bridge, "build_watch_candidate", build)
    check(client)
    session.watch_task.result(5)
    assert session.watch_status["rawLineCount"] == 2
    assert list(session.search_matches) == [1]
    check(client)
    session.watch_task.result(5)
    assert session.watch_status["rawLineCount"] == 3
    assert list(session.search_matches) == [1, 2]


def test_replacement_discards_candidate_before_publication(bridge, watched_file, monkeypatch):
    client, path = watched_file
    session = bridge._sessions["watch"]
    with path.open("ab") as writer:
        writer.write(b"discard me\n")
    original = file_bridge.build_watch_candidate

    def build(*args):
        candidate = original(*args)
        replacement = path.with_suffix(".new")
        replacement.write_bytes(b"replacement\n")
        replacement.replace(path)
        return candidate

    monkeypatch.setattr(file_bridge, "build_watch_candidate", build)
    check(client)
    session.watch_task.result(5)
    assert session.watch_status["state"] == "unavailable"
    assert session.watch_status["revision"] == 0
    assert len(session.line_offsets) == 1


def test_search_navigation_and_stats_use_committed_version(bridge, watched_file):
    client, path = watched_file
    session = bridge._sessions["watch"]
    assert bridge.search_ripgrep("watch", "ERROR", mode="highlight")
    if session.watch_task:
        session.watch_task.result(5)
    with path.open("ab") as writer:
        writer.write(b"ERROR new\nINFO new\n")
    check(client)
    session.watch_task.result(5)
    status = session.watch_status
    assert status["state"] == "ready"
    assert (status["rawLineCount"], status["matchCount"]) == (3, 1)
    # 导航与计数来自同一已提交版本
    assert bridge.get_search_match_index("watch", 0) == 1
    assert json.loads(bridge.get_search_matches_range("watch", 0, 5)) == [1]
    stats = json.loads(bridge.get_log_level_stats("watch"))
    assert (stats["ERROR"], stats["INFO"]) == (1, 1)


def test_watch_append_invalidates_reopen_cache(bridge, watched_file):
    client, path = watched_file
    first = bridge._sessions["watch"]
    bridge._cache.cache_offsets_memory(str(path), first.line_offsets)
    with path.open("ab") as writer:
        writer.write(b"second\n")
    check(client)
    first.watch_task.result(5)
    bridge.close_file("watch")
    assert bridge.open_file("watch", str(path))
    session = bridge._sessions["watch"]
    worker = session.workers.get("indexing")
    if worker:
        worker.wait(5)
    assert len(session.line_offsets) == 2

def test_append_uses_incremental_range_and_line_base(bridge, watched_file, monkeypatch):
    client, path = watched_file
    session = bridge._sessions["watch"]
    assert session.use_watch_reader()
    assert bridge.sync_layers("watch", json.dumps([{
        "id": "only-error", "type": "FILTER", "enabled": True,
        "config": {"query": "ERROR", "regex": False, "caseSensitive": True},
    }]), json.dumps({"query": "timeout", "mode": "filter"}))
    if session.watch_task:
        session.watch_task.result(5)

    calls = []
    original = file_bridge.PipelineWorker

    class SpyWorker(original):
        def __init__(self, *args, **kwargs):
            calls.append(kwargs)
            super().__init__(*args, **kwargs)

    monkeypatch.setattr(file_bridge, "PipelineWorker", SpyWorker)
    old_size = path.stat().st_size
    with path.open("ab") as writer:
        writer.write(b"ERROR timeout\nINFO timeout\n")
    check(client)
    session.watch_task.result(5)

    assert calls, "追加应触发增量分析"
    incremental = [c for c in calls if c.get("bounded_input") is not None]
    assert incremental, "追加分析必须使用 bounded input"
    assert incremental[-1]["bounded_input"].begin == old_size
    assert incremental[-1]["line_base"] == 1
    assert session.watch_status["state"] == "ready"
    assert list(session.visible_indices) == [1]


def test_time_filter_refresh_appends_only_in_range(bridge, tmp_path):
    """时间过滤 + 增量追加：只追加范围内新行，且清空陈旧时间索引。"""
    workspace = tmp_path / "ws"
    workspace.mkdir()
    bridge.set_workspace_dir(str(workspace))
    path = tmp_path / "watch_time.log"
    path.write_text(
        "2024-01-15 10:00:00 inside\n2024-01-15 10:30:00 outside\n",
        encoding="utf-8",
    )
    loaded = threading.Event()
    bridge.fileLoaded.connect(lambda *_: loaded.set())
    assert bridge.open_file("watch_time", str(path))
    assert loaded.wait(5)
    session = bridge._sessions["watch_time"]
    indexer = session.workers.get("indexing")
    if indexer:
        indexer.wait(5)

    finished = threading.Event()

    def on_finished(file_id, *_args):
        if file_id == "watch_time":
            finished.set()

    bridge.pipelineFinished.connect(on_finished)
    layers = json.dumps(
        [
            {
                "id": "time",
                "type": "TIME_RANGE",
                "enabled": True,
                "config": {
                    "pattern": r"^(\d{4}-\d{2}-\d{2}\s+\d{2}:\d{2}:\d{2})",
                    "format": "%Y-%m-%d %H:%M:%S",
                    "start": "2024-01-15 10:00:00",
                    "end": "2024-01-15 10:10:00",
                },
            }
        ]
    )
    try:
        assert bridge.sync_layers("watch_time", layers, "")
        assert finished.wait(10)
        assert list(session.base_visible_indices) == [0]
        assert session.time_index_cache, "初始同步应建立时间索引"

        updated = threading.Event()
        bridge.fileWatchUpdated.connect(lambda *_: updated.set())
        with path.open("ab") as writer:
            writer.write(
                b"2024-01-15 10:05:00 appended inside\n"
                b"2024-01-15 10:20:00 appended outside\n"
            )
        bridge.check_file_watch("watch_time")
        assert updated.wait(15)
        if session.watch_task:
            session.watch_task.result(10)
        assert list(session.base_visible_indices) == [0, 2]
        assert session.time_index_cache, "纯尾部追加应保留时间索引"
        cached = next(iter(session.time_index_cache.values()))
        assert cached.total_lines == 4, "追加分析后索引应扩展到新行数而非清空重建"
    finally:
        bridge.pipelineFinished.disconnect(on_finished)
        bridge.close_file("watch_time")


def test_duplicate_sync_does_not_trigger_full_analysis(bridge, watched_file):
    client, _ = watched_file
    session = bridge._sessions["watch"]
    assert session.use_watch_reader()
    layers = json.dumps([{
        "id": "only-error", "type": "FILTER", "enabled": True,
        "config": {"query": "ERROR", "regex": False, "caseSensitive": True},
    }])
    search = json.dumps({"query": "timeout", "mode": "filter"})
    assert bridge.sync_layers("watch", layers, search)
    if session.watch_task:
        session.watch_task.result(5)
    version = session.analysis_version
    assert bridge.sync_layers("watch", layers, search)
    assert session.analysis_version == version, "相同配置重复同步不应触发全量分析"


def test_relative_time_latest_anchor_full_recomputes_on_append(bridge, tmp_path):
    """latest 锚点随追加日志推进 cutoff，旧行需全量重算而非增量保留。"""
    path = tmp_path / "latest_watch.log"
    path.write_text(
        "2024-01-01T10:00:00Z INFO old\n2024-01-01T10:50:00Z INFO near\n",
        encoding="utf-8",
    )
    loaded = threading.Event()
    bridge.fileLoaded.connect(lambda *_: loaded.set())
    assert bridge.open_file("latest_watch", str(path))
    assert loaded.wait(5)
    session = bridge._sessions["latest_watch"]
    indexer = session.workers.get("indexing")
    if indexer:
        indexer.wait(5)
    finished = threading.Event()

    def on_finished(file_id, *_args):
        if file_id == "latest_watch":
            finished.set()

    bridge.pipelineFinished.connect(on_finished)
    layers = json.dumps(
        [
            {
                "id": "latest",
                "type": "RELATIVE_TIME_FILTER",
                "enabled": True,
                "config": {
                    "unit": "hours",
                    "value": "1",
                    "anchor": "latest",
                    "exclude_older": True,
                },
            }
        ]
    )
    try:
        assert bridge.sync_layers("latest_watch", layers, "")
        assert finished.wait(10)
        assert list(session.base_visible_indices) == [0, 1]

        updated = threading.Event()
        bridge.fileWatchUpdated.connect(lambda *_: updated.set())
        with path.open("ab") as writer:
            writer.write(b"2024-01-01T12:00:00Z INFO newest\n")
        bridge.check_file_watch("latest_watch")
        assert updated.wait(15)
        if session.watch_task:
            session.watch_task.result(10)
        assert list(session.base_visible_indices) == [2]
    finally:
        bridge.pipelineFinished.disconnect(on_finished)
        bridge.close_file("latest_watch")

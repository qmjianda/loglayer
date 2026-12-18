"""装饰层同步时的 StatsWorker 生命周期回归测试。"""

import json
import threading


def _open_and_wait(bridge, path, file_id="stats-life"):
    loaded = threading.Event()

    def on_loaded(fid, *args):
        if fid == file_id:
            loaded.set()

    bridge.fileLoaded.connect(on_loaded)
    try:
        assert bridge.open_file(file_id, str(path))
        assert loaded.wait(10)
        session = bridge._sessions[file_id]
        worker = session.workers.get("indexing")
        if worker:
            worker.wait(10)
        return session
    finally:
        bridge.fileLoaded.disconnect(on_loaded)


def _highlight(query):
    return {
        "id": "h1",
        "name": "高亮",
        "type": "HIGHLIGHT",
        "enabled": True,
        "config": {"query": query},
    }


def _wait_stats_worker(session, timeout=10):
    worker = session.workers.get("stats")
    if worker:
        worker.wait(timeout)
    return worker


def test_sync_decorations_retires_previous_stats_worker(bridge, tmp_path):
    path = tmp_path / "stats_life.log"
    path.write_text("ERROR one\nWARN two\nERROR three\n", encoding="utf-8")
    session = _open_and_wait(bridge, path)
    try:
        assert bridge.sync_decorations("stats-life", json.dumps([_highlight("ERROR")]))
        old_worker = session.workers.get("stats")
        assert old_worker is not None
        _wait_stats_worker(session)
        # 已完成 worker 未被取消，确保断言观测的是退役状态而非完成状态
        assert old_worker.is_cancelled() is False

        assert bridge.sync_decorations("stats-life", json.dumps([_highlight("WARN")]))
        assert old_worker.is_cancelled() is True, "旧 StatsWorker 应在重建前退役，避免进程/线程累积与旧统计覆盖"
        new_worker = session.workers.get("stats")
        assert new_worker is not None and new_worker is not old_worker
        _wait_stats_worker(session)
    finally:
        bridge.close_file("stats-life")


def test_sync_decorations_multiple_rapid_syncs_do_not_leak_workers(bridge, tmp_path):
    path = tmp_path / "stats_rapid.log"
    path.write_text("\n".join(f"line {i} {'ERROR' if i % 2 == 0 else 'WARN'}" for i in range(50)) + "\n", encoding="utf-8")
    session = _open_and_wait(bridge, path)
    try:
        workers = []
        for idx in range(4):
            assert bridge.sync_decorations(
                "stats-life", json.dumps([_highlight("ERROR" if idx % 2 == 0 else "WARN")])
            )
            worker = session.workers.get("stats")
            assert worker is not None
            workers.append(worker)
        for old in workers[:-1]:
            assert old.is_cancelled() is True
        _wait_stats_worker(session)
    finally:
        bridge.close_file("stats-life")

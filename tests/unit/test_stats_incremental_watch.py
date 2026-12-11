"""watch 追加后级别统计走增量合并，不再全量扫描。"""

import json
import os
import sys
import threading

sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "backend"))

from loglayer.bridge import FileBridge


def _open(bridge, path, file_id="stats"):
    loaded = threading.Event()
    bridge.fileLoaded.connect(lambda *_: loaded.set())
    assert bridge.open_file(file_id, str(path))
    assert loaded.wait(10)
    worker = bridge._sessions[file_id].workers.get("indexing")
    if worker:
        worker.wait(10)
    return bridge._sessions[file_id]


def test_watch_append_updates_level_stats_without_full_scan(tmp_path, monkeypatch, rg_path):
    path = tmp_path / "stats.log"
    path.write_text("ERROR old\nWARN old\nINFO old\n", encoding="utf-8")
    bridge = FileBridge()
    bridge._rg_path = rg_path
    try:
        session = _open(bridge, path)
        assert bridge.check_file_watch("stats")
        if session.watch_task:
            session.watch_task.result(10)
        initial = json.loads(bridge.get_log_level_stats("stats"))
        assert (initial["ERROR"], initial["WARN"], initial["INFO"]) == (1, 1, 1)

        def fail_scan(_path):
            raise AssertionError("append 后不应全量扫描 stats")

        monkeypatch.setattr(bridge, "_scan_log_level_stats", fail_scan)
        with path.open("ab") as writer:
            writer.write(b"ERROR new\nWARN new\nERROR WARN multi\n")
        assert bridge.check_file_watch("stats")
        session.watch_task.result(10)
        updated = json.loads(bridge.get_log_level_stats("stats"))
        # ERROR new + multi(ERROR 优先) => +2 ERROR；WARN new => +1 WARN
        assert (updated["ERROR"], updated["WARN"], updated["INFO"]) == (3, 2, 1)
    finally:
        bridge.close_file("stats")


def test_incremental_stats_falls_back_when_not_cached(tmp_path):
    path = tmp_path / "nocache.log"
    path.write_text("ERROR old\n", encoding="utf-8")
    bridge = FileBridge()
    try:
        _open(bridge, path, "nocache")
        # 未请求过统计时没有 latest，仍应可全量计算
        stats = json.loads(bridge.get_log_level_stats("nocache"))
        assert stats["ERROR"] == 1
    finally:
        bridge.close_file("nocache")

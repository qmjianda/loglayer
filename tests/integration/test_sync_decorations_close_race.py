"""sync_decorations 与 close_file 并发竞态回归测试（C11）。"""

import json
import threading

from loglayer.bridge import FileBridge


def _open_file(bridge, file_id, path):
    loaded = threading.Event()

    def on_loaded(fid, *args):
        if fid == file_id:
            loaded.set()

    bridge.fileLoaded.connect(on_loaded)
    try:
        assert bridge.open_file(file_id, str(path)) is True
        assert loaded.wait(10)
        session = bridge._sessions[file_id]
        worker = session.workers.get("indexing")
        if worker:
            worker.wait(10)
        return session
    finally:
        bridge.fileLoaded.disconnect(on_loaded)


def test_sync_decorations_serialized_with_close_file(tmp_path, monkeypatch):
    """渲染层同步期间并发 close_file 必须等待会话读锁，不能关闭后再启动统计 worker。"""
    path = tmp_path / "deco-race.log"
    path.write_text("ERROR one\nINFO two\n", encoding="utf-8")
    bridge = FileBridge()
    _open_file(bridge, "deco", path)

    entered = threading.Event()
    release = threading.Event()
    original_emit = bridge._emit_refresh_signal

    def blocking_emit(file_id):
        if file_id == "deco":
            entered.set()
            assert release.wait(5), "测试同步屏障超时"
        original_emit(file_id)

    monkeypatch.setattr(bridge, "_emit_refresh_signal", blocking_emit)

    sync_result = {}

    def run_sync():
        sync_result["ok"] = bridge.sync_decorations(
            "deco",
            json.dumps(
                [
                    {
                        "id": "h1",
                        "name": "高亮",
                        "type": "HIGHLIGHT",
                        "enabled": True,
                        "config": {"query": "ERROR"},
                    }
                ]
            ),
        )

    sync_thread = threading.Thread(target=run_sync, daemon=True)
    sync_thread.start()
    try:
        assert entered.wait(5), "sync_decorations 未到达屏障"

        close_done = threading.Event()

        def run_close():
            bridge.close_file("deco")
            close_done.set()

        close_thread = threading.Thread(target=run_close, daemon=True)
        close_thread.start()
        try:
            # 修复前 sync_decorations 未持有 read_lock，close 会立即完成；
            # 修复后 close 必须等同步临界区结束，避免关闭后继续写 session.workers/启动 worker。
            assert not close_done.wait(0.3), "close_file 在 sync_decorations 进行中提前完成"
        finally:
            release.set()
            sync_thread.join(5)
            close_thread.join(5)

        assert sync_result.get("ok") is True
        assert close_done.is_set()
        assert "deco" not in bridge._sessions
    finally:
        release.set()
        sync_thread.join(5)
        bridge.close_file("deco")

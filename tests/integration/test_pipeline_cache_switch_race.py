"""管线 CacheStore 查询与并发工作区切换竞态回归测试（C11）。"""

import threading
import time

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


def test_pipeline_cache_lookup_survives_concurrent_workspace_switch(tmp_path):
    """_start_pipeline 查询过滤缓存期间并发切换工作区不得关闭旧 CacheStore 的 SQLite 连接。"""
    ws1 = tmp_path / "ws1"
    ws2 = tmp_path / "ws2"
    ws1.mkdir()
    ws2.mkdir()
    log = ws1 / "app.log"
    log.write_text("ERROR alpha\nINFO beta\n", encoding="utf-8")

    bridge = FileBridge()
    bridge.set_workspace_dir(str(ws1))
    _open_file(bridge, "cache-race", log)
    layer = bridge._registry.create_layer_instance("FILTER", {"query": "ERROR"})
    assert layer is not None

    cache_store = bridge._get_cache_store()
    assert cache_store is not None
    orig_get_pipeline = cache_store.get_pipeline
    switch_done = threading.Event()

    def blocking_get_pipeline(file_path, layers_hash):
        switcher = threading.Thread(
            target=lambda: (bridge.set_workspace_dir(str(ws2)), switch_done.set()),
            daemon=True,
        )
        switcher.start()
        time.sleep(0.15)
        return orig_get_pipeline(file_path, layers_hash)

    cache_store.get_pipeline = blocking_get_pipeline
    try:
        bridge._start_pipeline("cache-race", [layer])
    finally:
        bridge.close_file("cache-race")
        switch_done.wait(5)

    assert bridge._workspace_dir == str(ws2)

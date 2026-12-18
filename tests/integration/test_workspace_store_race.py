"""工作区统一存储 API 与并发工作区切换竞态回归测试（C11）。"""

import threading
import time

from loglayer.bridge import FileBridge


def test_set_workspace_state_survives_concurrent_workspace_switch(tmp_path):
    """写工作区 KV 期间并发切换工作区不得关闭正在使用的 WorkspaceStore 连接。"""
    ws1 = tmp_path / "ws1"
    ws2 = tmp_path / "ws2"
    ws1.mkdir()
    ws2.mkdir()

    bridge = FileBridge()
    bridge.set_workspace_dir(str(ws1))
    store = bridge._workspace_store
    assert store is not None
    orig_put = store.put
    switch_done = threading.Event()

    def blocking_put(key, value):
        # 在 set_workspace_state 已取得 ws1 store、尚未写入时触发并发工作区切换
        switcher = threading.Thread(
            target=lambda: (bridge.set_workspace_dir(str(ws2)), switch_done.set()),
            daemon=True,
        )
        switcher.start()
        time.sleep(0.15)
        return orig_put(key, value)

    store.put = blocking_put
    try:
        assert bridge.set_workspace_state(str(ws1), "layout", '{"ok":true}') is True
    finally:
        switch_done.wait(5)

    assert bridge._workspace_dir == str(ws2)
    assert bridge.get_workspace_state("layout", str(ws1)) == '{"ok":true}'

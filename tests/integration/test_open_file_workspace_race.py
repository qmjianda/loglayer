"""open_file 与并发工作区切换竞态回归测试（C11 / E2E picker 偶发超时根因）。"""

import threading
import time

from loglayer.bridge import FileBridge


def test_open_file_survives_concurrent_workspace_switch(tmp_path):
    """open_file 使用缓存期间并发 set_workspace_dir 不得关闭其缓存导致打开失败。"""
    ws1 = tmp_path / "ws1"
    ws2 = tmp_path / "ws2"
    ws1.mkdir()
    ws2.mkdir()
    target = ws2 / "second.log"
    target.write_text("second line\n", encoding="utf-8")

    bridge = FileBridge()
    bridge.set_workspace_dir(str(ws1))
    cache = bridge._cache
    assert cache is not None
    orig_get_offsets = cache.get_offsets
    switch_done = threading.Event()

    def blocking_get_offsets(file_path, encoding="utf-8"):
        # 在 open_file 已取得旧缓存、尚未完成 get_offsets 时模拟自动保存触发工作区切换
        switcher = threading.Thread(
            target=lambda: (bridge.set_workspace_dir(str(ws2)), switch_done.set()),
            daemon=True,
        )
        switcher.start()
        time.sleep(0.15)
        return orig_get_offsets(file_path, encoding)

    cache.get_offsets = blocking_get_offsets
    try:
        assert bridge.open_file("race", str(target)) is True
        assert bridge._sessions["race"].path == str(target)
    finally:
        bridge.close_file("race")
        switch_done.wait(5)
        bridge.set_workspace_dir(str(ws2))

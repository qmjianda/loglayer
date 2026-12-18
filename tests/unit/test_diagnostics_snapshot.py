"""诊断接口并发快照回归测试：会话表变动与属性切换不得导致 /api/diagnostics 失败。"""

import json
import threading

from loglayer.bridge import FileBridge


class _FakeSession:
    def __init__(self, path="/tmp/fake.log", workers=None, matches=None, visible=None):
        self.read_lock = threading.RLock()
        self.workers = workers if workers is not None else {}
        self.path = path
        self.search_matches = matches
        self.visible_indices = visible


def test_get_diagnostics_snapshots_session_map_before_iteration():
    """遍历期间打开/关闭文件导致 _sessions 变动时仍返回快照而非 RuntimeError。"""
    bridge = FileBridge()
    removed = {"done": False}

    class MutatingWorkers(dict):
        def get(self, key, default=None):
            if not removed["done"]:
                removed["done"] = True
                bridge._sessions.pop("second", None)
            return super().get(key, default)

    bridge._sessions = {
        "first": _FakeSession(workers=MutatingWorkers()),
        "second": _FakeSession(path="/tmp/second.log"),
    }

    diag = json.loads(bridge.get_diagnostics())

    assert set(diag["sessions"]) == {"first", "second"}
    assert removed["done"] is True


def test_get_diagnostics_reads_session_attributes_once_into_local_snapshot():
    """管线提交将 search_matches 由数组置空时不得在 is not None 与 len 间二次读取崩溃。"""

    class TogglingSession:
        def __init__(self):
            self.read_lock = threading.RLock()
            self.workers = {}
            self.path = "/tmp/toggle.log"
            self.visible_indices = [0, 1]
            self._match_reads = 0

        @property
        def search_matches(self):
            self._match_reads += 1
            return [0, 1] if self._match_reads == 1 else None

    bridge = FileBridge()
    bridge._sessions = {"toggle": TogglingSession()}

    diag = json.loads(bridge.get_diagnostics())

    assert diag["sessions"]["toggle"]["matches"] == 2
    assert diag["sessions"]["toggle"]["visible"] == 2

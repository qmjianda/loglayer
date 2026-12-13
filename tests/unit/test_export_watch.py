import json
import os
import sys
import threading

sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "backend"))

from loglayer.bridge import FileBridge


def test_export_works_after_watch_reader(tmp_path):
    path = tmp_path / "export.log"
    path.write_text("first\nsecond\n", encoding="utf-8")
    bridge = FileBridge()
    loaded = threading.Event()
    bridge.fileLoaded.connect(lambda *_: loaded.set())
    assert bridge.open_file("export", str(path))
    assert loaded.wait(10)
    worker = bridge._sessions["export"].workers.get("indexing")
    if worker:
        worker.wait(10)
    assert bridge._sessions["export"].use_watch_reader()
    for fmt in ("txt", "json", "csv"):
        result = bridge.export_visible_content("export", fmt, True)
        assert result.get("content"), (fmt, result)
        assert "first" in result["content"]
    bridge.close_file("export")


class _RotatingReader:
    """第二次 validate 时模拟文件轮转。"""

    def __init__(self, data: bytes):
        self.data = data
        self.validate_calls = 0

    def validate(self, baseline):
        self.validate_calls += 1
        if self.validate_calls >= 2:
            raise OSError("rotated")

    def read(self, start, end, size, limit):
        return self.data[start : min(end, start + limit)]


def test_export_returns_view_unavailable_when_watch_changes(tmp_path):
    path = tmp_path / "rotate.log"
    path.write_text("first\nsecond\n", encoding="utf-8")
    bridge = FileBridge()
    loaded = threading.Event()
    bridge.fileLoaded.connect(lambda *_: loaded.set())
    try:
        assert bridge.open_file("export", str(path))
        assert loaded.wait(10)
        worker = bridge._sessions["export"].workers.get("indexing")
        if worker:
            worker.wait(10)

        session = bridge._sessions["export"]
        data = path.read_bytes()
        session.watch_reader = _RotatingReader(data)
        session.size = len(data)

        result = bridge.export_visible_content("export", "txt", True)
        assert result == {"error": "file_view_unavailable"}
    finally:
        bridge.close_file("export")

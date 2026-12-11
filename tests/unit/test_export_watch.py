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

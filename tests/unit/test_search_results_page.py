"""搜索结果批量页：只读取匹配行，并标记被过滤层隐藏的匹配。"""

import json
import os
import sys
import threading
from array import array

sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "backend"))

from loglayer.bridge import FileBridge


def _open_bridge_file(bridge, path, file_id="page"):
    loaded = threading.Event()
    bridge.fileLoaded.connect(lambda *_: loaded.set())
    assert bridge.open_file(file_id, str(path))
    assert loaded.wait(10)
    worker = bridge._sessions[file_id].workers.get("indexing")
    if worker:
        worker.wait(10)
    return bridge._sessions[file_id]


def test_page_returns_only_matched_rows(tmp_path, rg_path):
    path = tmp_path / "page.log"
    path.write_text(
        "".join(f"line {i} other\n" for i in range(1000))
        .replace("line 3 other\n", "line 3 MATCH\n", 1)
        .replace("line 900 other\n", "line 900 MATCH\n", 1),
        encoding="utf-8",
    )
    bridge = FileBridge()
    bridge._rg_path = rg_path
    try:
        session = _open_bridge_file(bridge, path)
        session.search_matches = array("I", [3, 900])
        rows = json.loads(bridge.get_search_results_page("page", 0, 10))
        assert [row["rank"] for row in rows] == [0, 1]
        assert [row["visualIndex"] for row in rows] == [3, 900]
        assert rows[0]["content"] == "line 3 MATCH "
        assert all(row["hidden"] is False for row in rows)
    finally:
        bridge.close_file("page")


def test_page_marks_hidden_matches(tmp_path, rg_path):
    path = tmp_path / "hidden.log"
    path.write_text("keep MATCH\nhidden MATCH\nkeep two\n", encoding="utf-8")
    bridge = FileBridge()
    bridge._rg_path = rg_path
    try:
        session = _open_bridge_file(bridge, path)
        # physical 1 被过滤，只剩 physical 0/2 可见
        session.search_matches = array("I", [0, 1])
        session.visible_indices = array("I", [0, 2])
        rows = json.loads(bridge.get_search_results_page("page", 0, 10))
        assert rows[0]["hidden"] is False
        assert rows[0]["visualIndex"] == 0
        assert rows[1]["hidden"] is True
        assert rows[1]["visualIndex"] == -1
        assert "hidden MATCH" in rows[1]["content"]
    finally:
        bridge.close_file("page")


def test_page_clamps_count(tmp_path, rg_path):
    path = tmp_path / "many.log"
    path.write_text("".join(f"MATCH {i}\n" for i in range(20)), encoding="utf-8")
    bridge = FileBridge()
    bridge._rg_path = rg_path
    try:
        session = _open_bridge_file(bridge, path)
        session.search_matches = array("I", range(20))
        rows = json.loads(bridge.get_search_results_page("page", 0, 5))
        assert len(rows) == 5
    finally:
        bridge.close_file("page")

"""LineContentView 统一行读取语义的验收测试。"""

import json
import os
import sys
import threading
from array import array

sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "..", "backend"))

from loglayer.bridge import FileBridge
from loglayer.core import LayerStage


def _open_bridge_file(bridge, path, file_id="content"):
    loaded = threading.Event()
    bridge.fileLoaded.connect(lambda *_: loaded.set())
    assert bridge.open_file(file_id, str(path))
    assert loaded.wait(10)
    session = bridge._sessions[file_id]
    worker = session.workers.get("indexing")
    if worker:
        worker.wait(10)
    return session


class MaskLayer:
    """最小 LOGIC/Transform 图层：把 secret 替换成 ***。"""

    stage = LayerStage.LOGIC

    def process_line(self, content):
        return content.replace("secret", "***")


def test_transform_applied_across_all_read_paths(tmp_path):
    path = tmp_path / "transform.log"
    path.write_text("secret alpha\nsecret beta\n", encoding="utf-8")
    bridge = FileBridge()
    try:
        session = _open_bridge_file(bridge, path)
        session.layer_instances = [MaskLayer()]
        session.rendering_cache.clear()

        lines = json.loads(bridge.read_processed_lines("content", 0, 2))
        assert [line["content"].strip() for line in lines] == ["*** alpha", "*** beta"]

        preview = json.loads(bridge.get_lines_by_indices("content", [0]))
        assert preview[0]["text"] == "*** alpha"

        session.search_matches = array("I", [0, 1])
        page = json.loads(bridge.get_search_results_page("content", 0, 2))
        assert [row["content"].strip() for row in page] == ["*** alpha", "*** beta"]

        # 只保留 physical 1 可见：physical 0 的匹配应标记 hidden，但内容仍应用 Transform
        session.visible_indices = array("I", [1])
        hidden = json.loads(bridge.get_search_results_page("content", 0, 1))
        assert hidden[0]["hidden"] is True
        assert hidden[0]["visualIndex"] == -1
        assert "*** alpha" in hidden[0]["content"]

        # 导出使用完整可见视图
        session.visible_indices = None
        exported = bridge.export_visible_content("content", "txt", False)
        assert "*** alpha" in exported["content"]
        assert "*** beta" in exported["content"]
        assert "secret" not in exported["content"]
    finally:
        bridge.close_file("content")


def test_truncation_and_crlf_contract(tmp_path):
    long_line = "x" * 12000
    path = tmp_path / "long.log"
    path.write_bytes((long_line + "\r\nshort\r\n").encode("utf-8"))
    bridge = FileBridge()
    try:
        session = _open_bridge_file(bridge, path)
        session.rendering_cache.clear()

        lines = json.loads(bridge.read_processed_lines("content", 0, 1))
        content = lines[0]["content"]
        assert content.endswith("... [truncated]")
        assert len(content) == 10000 + len("... [truncated]")
        assert "\r" not in content
        assert "\n" not in content

        preview = json.loads(bridge.get_lines_by_indices("content", [0]))
        text = preview[0]["text"]
        assert len(text) <= 200
        assert "... [truncated]" not in text

        exported = bridge.export_visible_content("content", "txt", False)
        assert "... [truncated]" in exported["content"]
        assert "short" in exported["content"]
    finally:
        bridge.close_file("content")


def test_visible_cache_avoids_second_read(tmp_path):
    path = tmp_path / "cache.log"
    path.write_text("one\ntwo\n", encoding="utf-8")
    bridge = FileBridge()
    try:
        session = _open_bridge_file(bridge, path)
        session.rendering_cache.clear()

        calls = []
        original = session.read_bytes

        def counting(start, end, limit):
            calls.append((start, end, limit))
            return original(start, end, limit)

        session.read_bytes = counting
        try:
            first = json.loads(bridge.read_processed_lines("content", 0, 1))
            assert len(calls) == 1
            second = json.loads(bridge.read_processed_lines("content", 0, 1))
        finally:
            session.read_bytes = original

        assert second == first
        assert len(calls) == 1
    finally:
        bridge.close_file("content")

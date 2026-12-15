"""书签索引/注释校验验收测试。"""

import json
import threading

from loglayer.bridge import FileBridge
from loglayer.builtin.bookmark import BookmarkLayer


def _open_bridge_file(bridge, path, file_id="bm"):
    loaded = threading.Event()
    bridge.fileLoaded.connect(lambda *_: loaded.set())
    assert bridge.open_file(file_id, str(path))
    assert loaded.wait(5)
    session = bridge._sessions[file_id]
    worker = session.workers.get("indexing")
    if worker:
        worker.wait(5)
    return session


def test_layer_filters_negative_indices_and_non_string_comments():
    layer = BookmarkLayer(
        {"bookmarks": {"-1": "bad", "0": "ok", "2": None, "3": 5}}
    )

    assert layer.bookmarks == {0: "ok", 2: "", 3: ""}
    layer.toggle(-1)
    layer.toggle(True)
    layer.toggle("1")
    assert layer.bookmarks == {0: "ok", 2: "", 3: ""}

    layer.toggle(1)
    layer.set_comment(-1, "bad")
    layer.set_comment(1, None)
    assert layer.bookmarks[1] == ""
    layer.set_comment(1, "hello")
    assert layer.bookmarks[1] == "hello"


def test_toggle_bookmark_rejects_invalid_indices(tmp_path):
    path = tmp_path / "bookmarks.log"
    path.write_text("one\ntwo\nthree\n", encoding="utf-8")

    bridge = FileBridge()
    try:
        _open_bridge_file(bridge, path)
        assert json.loads(bridge.toggle_bookmark("bm", -1)) == {}
        assert json.loads(bridge.toggle_bookmark("bm", 3)) == {}
        assert json.loads(bridge.toggle_bookmark("bm", True)) == {}
        assert json.loads(bridge.get_bookmarks("bm")) == {}

        assert json.loads(bridge.toggle_bookmark("bm", 1)) == {"1": ""}
        assert json.loads(bridge.get_bookmarks("bm")) == {"1": ""}
    finally:
        bridge.close_file("bm")


def test_get_bookmarks_and_nearest_ignore_out_of_range_entries(tmp_path):
    path = tmp_path / "bookmarks.log"
    path.write_text("one\ntwo\nthree\n", encoding="utf-8")

    bridge = FileBridge()
    try:
        session = _open_bridge_file(bridge, path)
        layer = bridge._get_bookmark_layer(session)
        if layer is None:
            bridge.toggle_bookmark("bm", 1)
            layer = bridge._get_bookmark_layer(session)
        assert layer is not None
        layer.bookmarks = {-1: "", 1: "", 99: ""}

        assert json.loads(bridge.get_bookmarks("bm")) == {"1": ""}
        assert bridge.get_nearest_bookmark_index("bm", 0, "next") == 1
        assert bridge.get_nearest_bookmark_index("bm", 0, "prev") == 1
    finally:
        bridge.close_file("bm")


def test_bookmark_comment_update_bounds(tmp_path):
    path = tmp_path / "bookmarks.log"
    path.write_text("one\ntwo\nthree\n", encoding="utf-8")

    bridge = FileBridge()
    try:
        _open_bridge_file(bridge, path)
        bridge.toggle_bookmark("bm", 1)

        assert json.loads(bridge.update_bookmark_comment("bm", -1, "bad")) == {"1": ""}
        assert json.loads(bridge.update_bookmark_comment("bm", 3, "bad")) == {"1": ""}
        assert json.loads(bridge.update_bookmark_comment("bm", 1, "hello")) == {
            "1": "hello"
        }
    finally:
        bridge.close_file("bm")

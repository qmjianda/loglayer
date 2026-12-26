"""文件编码端到端验收测试（后端桥接层）。

覆盖 spec `file-encoding-support` 的自动检测、统一解码、搜索/过滤/统计/时间索引/导出、
手动切换编码、缓存隔离与文件监视。
"""

import json
import os
import sys
import threading
import time

import pytest

sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "backend"))

from loglayer.bridge import FileBridge, StatsWorker
from loglayer.bridge.search_matching import compute_search_matches


LINES = [
    "2026-12-14 10:00:00 ERROR 错误 中文搜索 alpha",
    "2026-12-14 10:00:01 INFO 正常 中文搜索 beta",
    "2026-12-14 10:05:00 WARN 警告 其他 gamma",
    "2026-12-14 10:10:00 ERROR 错误 中文搜索 delta",
]
TEXT = "\n".join(LINES) + "\n"

GB18030_LINES = [
    "2026-12-14 10:00:00 ERROR 错误 𠀀 中文搜索",
    "2026-12-14 10:00:01 INFO 正常 中文搜索",
]
GB18030_TEXT = "\n".join(GB18030_LINES) + "\n"


def _encode(text: str, encoding: str, bom: bool = False) -> bytes:
    if encoding == "utf-8":
        data = text.encode("utf-8")
        return (b"\xef\xbb\xbf" + data) if bom else data
    if encoding == "utf-16-le":
        data = text.encode("utf-16-le")
        return (b"\xff\xfe" + data) if bom else data
    if encoding == "utf-16-be":
        data = text.encode("utf-16-be")
        return (b"\xfe\xff" + data) if bom else data
    return text.encode(encoding)


def _open_file(bridge, file_id, path, encoding=None, timeout=10):
    loaded = []
    event = threading.Event()

    def on_loaded(fid, payload):
        if fid == file_id:
            loaded.append(json.loads(payload))
            event.set()

    bridge.fileLoaded.connect(on_loaded)
    try:
        if encoding is None:
            ok = bridge.open_file(file_id, str(path))
        else:
            ok = bridge.open_file(file_id, str(path), encoding=encoding)
        assert ok
        assert event.wait(timeout), "fileLoaded 超时"
        session = bridge._sessions[file_id]
        worker = session.workers.get("indexing")
        if worker:
            worker.wait(timeout)
        return session, loaded[-1]
    finally:
        bridge.fileLoaded.disconnect(on_loaded)


def _sync_and_wait(bridge, file_id, layers, search_config, timeout=15):
    event = threading.Event()

    def on_finished(fid, *args):
        if fid == file_id:
            event.set()

    bridge.pipelineFinished.connect(on_finished)
    try:
        assert bridge.sync_layers(
            file_id,
            json.dumps(layers),
            json.dumps(search_config) if search_config is not None else None,
        )
        assert event.wait(timeout), "pipelineFinished 超时"
    finally:
        bridge.pipelineFinished.disconnect(on_finished)


def _wait_for(predicate, timeout=10, interval=0.05):
    deadline = time.time() + timeout
    while time.time() < deadline:
        if predicate():
            return True
        time.sleep(interval)
    return False


def _search_config(query, **overrides):
    config = {
        "query": query,
        "regex": False,
        "caseSensitive": False,
        "wholeWord": False,
        "mode": "highlight",
    }
    config.update(overrides)
    return config


@pytest.mark.parametrize(
    ("encoding", "bom", "expected", "source", "label"),
    [
        ("utf-8", True, "utf-8", "bom", "UTF-8"),
        ("gbk", False, "gbk", "detected", "GBK"),
        ("utf-16-le", True, "utf-16-le", "bom", "UTF-16 LE"),
        ("utf-16-be", True, "utf-16-be", "bom", "UTF-16 BE"),
        ("utf-16-le", False, "utf-16-le", "utf-16", "UTF-16 LE"),
        ("utf-16-be", False, "utf-16-be", "utf-16", "UTF-16 BE"),
    ],
)
def test_open_file_reports_encoding_and_decodes_content(
    tmp_path, encoding, bom, expected, source, label
):
    path = tmp_path / f"enc-{encoding}-{bom}.log"
    path.write_bytes(_encode(TEXT, encoding, bom=bom))
    bridge = FileBridge()
    try:
        session, payload = _open_file(bridge, "enc", path)
        assert session.encoding == expected
        assert payload["encoding"] == expected
        assert payload["encodingLabel"] == label
        assert payload["encodingSource"] == source
        assert payload["lineCount"] == len(LINES)

        rows = json.loads(bridge.read_processed_lines("enc", 0, len(LINES)))
        contents = [row["content"].strip() for row in rows]
        assert contents == LINES
        assert "\ufeff" not in contents[0]
        assert all("\x00" not in line for line in contents)

        preview = json.loads(bridge.get_lines_by_indices("enc", [0, 3]))
        assert [item["text"] for item in preview] == [LINES[0], LINES[3]]
        exported = bridge.export_visible_content("enc", "txt", False)
        assert "错误" in exported["content"]
        assert "中文搜索" in exported["content"]
        assert "\ufffd" not in exported["content"]
    finally:
        bridge.close_file("enc")


def test_open_utf8_bom_first_line_has_no_bom_marker(tmp_path):
    path = tmp_path / "utf8-bom.log"
    path.write_bytes(_encode("第一行\n第二行\n", "utf-8", bom=True))
    bridge = FileBridge()
    try:
        session, payload = _open_file(bridge, "bom", path)
        assert session.encoding == "utf-8"
        assert payload["encodingSource"] == "bom"
        assert list(session.line_offsets) == [3, 13]
        rows = json.loads(bridge.read_processed_lines("bom", 0, 2))
        assert [row["content"].strip() for row in rows] == ["第一行", "第二行"]
        assert not rows[0]["content"].startswith("\ufeff")
    finally:
        bridge.close_file("bom")


def test_open_gb18030_auto_detects_four_byte_chars(tmp_path):
    path = tmp_path / "gb18030.log"
    path.write_bytes(_encode(GB18030_TEXT, "gb18030"))
    bridge = FileBridge()
    try:
        session, payload = _open_file(bridge, "gb18030", path)
        assert session.encoding == "gb18030"
        assert payload["encoding"] == "gb18030"
        rows = json.loads(bridge.read_processed_lines("gb18030", 0, 2))
        assert [row["content"].strip() for row in rows] == GB18030_LINES
        assert "𠀀" in rows[0]["content"]

        _sync_and_wait(bridge, "gb18030", [], _search_config("𠀀 中文搜索"))
        assert list(session.search_matches) == [0]
    finally:
        bridge.close_file("gb18030")


def test_empty_file_reports_utf8(tmp_path):
    path = tmp_path / "empty.log"
    path.write_bytes(b"")
    bridge = FileBridge()
    try:
        session, payload = _open_file(bridge, "empty", path)
        assert session.encoding == "utf-8"
        assert payload["encoding"] == "utf-8"
        assert payload["encodingLabel"] == "UTF-8"
    finally:
        bridge.close_file("empty")


@pytest.mark.parametrize(
    ("encoding", "bom"),
    [
        ("gbk", False),
        ("utf-16-le", True),
        ("utf-16-be", True),
    ],
)
def test_unified_encoding_paths_match_utf8(tmp_path, encoding, bom):
    path = tmp_path / f"paths-{encoding}.log"
    path.write_bytes(_encode(TEXT, encoding, bom=bom))
    bridge = FileBridge()
    try:
        session, _ = _open_file(bridge, "paths", path)

        # 搜索匹配
        _sync_and_wait(bridge, "paths", [], _search_config("中文搜索"))
        assert list(session.search_matches) == [0, 1, 3]
        rows = json.loads(bridge.get_search_results_page("paths", 0, 3))
        assert [row["content"].strip() for row in rows] == [
            LINES[0],
            LINES[1],
            LINES[3],
        ]

        # 原生过滤管线
        filter_layer = {
            "id": "filter-zh",
            "type": "FILTER",
            "name": "过滤",
            "enabled": True,
            "config": {"query": "中文搜索", "regex": False, "caseSensitive": False},
        }
        _sync_and_wait(bridge, "paths", [filter_layer], None)
        assert list(session.visible_indices) == [0, 1, 3]

        # 时间范围预过滤
        time_layer = {
            "id": "time-range",
            "type": "TIME_RANGE",
            "name": "时间范围",
            "enabled": True,
            "config": {
                "pattern": r"^(\d{4}-\d{2}-\d{2}\s+\d{2}:\d{2}:\d{2})",
                "format": "%Y-%m-%d %H:%M:%S",
                "start": "2026-12-14 10:00:00",
                "end": "2026-12-14 10:05:00",
            },
        }
        _sync_and_wait(bridge, "paths", [time_layer], None)
        assert list(session.visible_indices) == [0, 1, 2]

        # 级别统计
        stats = json.loads(bridge.get_log_level_stats("paths"))
        assert stats["ERROR"] == 2
        assert stats["INFO"] == 1
        assert stats["WARN"] == 1
        assert stats["DEBUG"] == 0
    finally:
        bridge.close_file("paths")


@pytest.mark.parametrize(
    ("encoding", "bom"), [("gbk", False), ("utf-16-le", True)]
)
def test_search_matching_function_accepts_encoding(tmp_path, encoding, bom):
    path = tmp_path / f"search-{encoding}.log"
    path.write_bytes(_encode(TEXT, encoding, bom=bom))
    matches = compute_search_matches(
        FileBridge()._get_rg_path(),
        str(path),
        _search_config("中文搜索"),
        encoding=encoding,
    )
    assert list(matches) == [0, 1, 3]


def test_set_file_encoding_rebuilds_content_and_restores_auto(tmp_path):
    path = tmp_path / "switch.log"
    text = "2026-12-14 10:00:00 ERROR 测试日志 成功\n2026-12-14 10:00:01 INFO 正常 警告 失败\n"
    path.write_bytes(_encode(text, "utf-8"))
    bridge = FileBridge()
    try:
        session, _ = _open_file(bridge, "switch", path)
        assert session.encoding == "utf-8"

        loaded = []
        event = threading.Event()

        def on_loaded(fid, payload):
            if fid == "switch":
                loaded.append(json.loads(payload))
                event.set()

        bridge.fileLoaded.connect(on_loaded)
        try:
            assert bridge.set_file_encoding("switch", "gbk") is True
            assert event.wait(10)
        finally:
            bridge.fileLoaded.disconnect(on_loaded)
        assert session.encoding == "gbk"
        assert loaded[-1]["encoding"] == "gbk"
        assert loaded[-1]["encodingSource"] == "user"
        # UTF-8 字节按 GBK 解码后内容发生变化，证明解码路径已切换
        rows = json.loads(bridge.read_processed_lines("switch", 0, 1))
        assert rows[0]["content"].strip() != text.splitlines()[0]

        event.clear()
        loaded.clear()
        bridge.fileLoaded.connect(on_loaded)
        try:
            assert bridge.set_file_encoding("switch", "auto") is True
            assert event.wait(10)
        finally:
            bridge.fileLoaded.disconnect(on_loaded)
        assert session.encoding == "utf-8"
        assert loaded[-1]["encoding"] == "utf-8"
        assert loaded[-1]["encodingSource"] != "user"
        rows = json.loads(bridge.read_processed_lines("switch", 0, 2))
        assert [row["content"].strip() for row in rows] == text.splitlines()
    finally:
        bridge.close_file("switch")


def test_set_file_encoding_rejects_unknown_without_changing_session(tmp_path):
    path = tmp_path / "invalid.log"
    path.write_bytes(_encode(TEXT, "gbk"))
    bridge = FileBridge()
    try:
        session, _ = _open_file(bridge, "invalid", path)
        before = session.encoding
        assert before == "gbk"
        assert bridge.set_file_encoding("invalid", "not-a-real-encoding") is False
        assert session.encoding == before
        rows = json.loads(bridge.read_processed_lines("invalid", 0, 4))
        assert [row["content"].strip() for row in rows] == LINES
    finally:
        bridge.close_file("invalid")


def test_set_file_encoding_invalidates_search_cache(tmp_path):
    path = tmp_path / "search-switch.log"
    path.write_text("ERROR 测试日志\nINFO 正常\n", encoding="utf-8")
    bridge = FileBridge()
    try:
        session, _ = _open_file(bridge, "search-switch", path)
        _sync_and_wait(bridge, "search-switch", [], _search_config("测试日志"))
        assert list(session.search_matches) == [0]

        assert bridge.set_file_encoding("search-switch", "gbk") is True
        assert _wait_for(
            lambda: session.encoding == "gbk"
            and session.search_matches is not None
            and list(session.search_matches) == []
        )
        assert list(session.search_matches) == []

        assert bridge.set_file_encoding("search-switch", "auto") is True
        assert _wait_for(
            lambda: session.encoding == "utf-8"
            and session.search_matches is not None
            and list(session.search_matches) == [0]
        )
    finally:
        bridge.close_file("search-switch")


def test_offset_cache_is_isolated_by_encoding(tmp_path):
    path = tmp_path / "cache-encoding.log"
    # 同时是合法 UTF-16LE 与 UTF-16BE：LE 下有两行，BE 下无换行
    path.write_bytes(b"\x61\x00\x0a\x00\x62\x00\x62\x00\x0a\x00")
    bridge = FileBridge()
    try:
        session, _ = _open_file(bridge, "cache-encoding", path, encoding="utf-16-le")
        assert session.encoding == "utf-16-le"
        assert list(session.line_offsets) == [0, 4]
        bridge.close_file("cache-encoding")

        # 同一文件显式按 UTF-16BE 打开时，不得复用 UTF-16LE 偏移缓存
        session2, payload = _open_file(
            bridge, "cache-encoding", path, encoding="utf-16-be"
        )
        assert session2.encoding == "utf-16-be"
        assert payload["encodingSource"] == "user"
        assert list(session2.line_offsets) != [0, 4]
    finally:
        bridge.close_file("cache-encoding")


@pytest.mark.parametrize(
    ("encoding", "bom"), [("gbk", False), ("utf-16-be", True)]
)
def test_stats_worker_supports_encoding(tmp_path, encoding, bom):
    class ErrorLayer:
        id = "error"

        def stats_query(self):
            return {
                "query": "ERROR",
                "regex": False,
                "caseSensitive": False,
                "wholeWord": False,
            }

    path = tmp_path / f"stats-{encoding}.log"
    path.write_bytes(_encode(TEXT, encoding, bom=bom))
    bridge = FileBridge()
    worker = StatsWorker(
        bridge._get_rg_path(),
        [ErrorLayer()],
        str(path),
        len(LINES),
        encoding=encoding,
    )
    done = threading.Event()
    result = {}

    def on_finished(payload):
        result["stats"] = json.loads(payload)
        done.set()

    worker.finished.connect(on_finished)
    worker.start()
    assert done.wait(10)
    assert result["stats"]["error"]["count"] == 2


def test_open_file_accepts_explicit_encoding(tmp_path):
    path = tmp_path / "explicit.log"
    path.write_bytes(_encode(TEXT, "gbk"))
    bridge = FileBridge()
    try:
        session, payload = _open_file(bridge, "explicit", path, encoding="gbk")
        assert session.encoding == "gbk"
        assert payload["encodingSource"] == "user"
        rows = json.loads(bridge.read_processed_lines("explicit", 0, 4))
        assert [row["content"].strip() for row in rows] == LINES
    finally:
        bridge.close_file("explicit")


def test_watch_append_uses_session_encoding_gbk(tmp_path):
    path = tmp_path / "watch-gbk.log"
    old_line = "2026-12-14 10:00:00 ERROR 错误 中文日志 用户登录失败 旧行"
    new_line = "2026-12-14 10:00:01 INFO 正常 中文日志 用户登录成功 新行"
    path.write_bytes(_encode(old_line + "\n", "gbk"))
    bridge = FileBridge()
    try:
        session, _ = _open_file(bridge, "watch-gbk", path)
        assert session.encoding == "gbk"
        assert bridge.check_file_watch("watch-gbk")
        if session.watch_task:
            session.watch_task.result(10)
        with path.open("ab") as writer:
            writer.write(_encode(new_line + "\n", "gbk"))
        assert bridge.check_file_watch("watch-gbk")
        if session.watch_task:
            session.watch_task.result(10)
        assert len(session.line_offsets) == 2
        rows = json.loads(bridge.read_processed_lines("watch-gbk", 1, 1))
        assert rows[0]["content"].strip() == new_line
    finally:
        bridge.close_file("watch-gbk")


def test_watch_append_uses_session_encoding_utf16(tmp_path):
    path = tmp_path / "watch-utf16.log"
    path.write_bytes(_encode("2026-12-14 10:00:00 ERROR 旧行\n", "utf-16-le", bom=True))
    bridge = FileBridge()
    try:
        session, _ = _open_file(bridge, "watch-utf16", path)
        assert session.encoding == "utf-16-le"
        initial_stats = json.loads(bridge.get_log_level_stats("watch-utf16"))
        assert initial_stats["ERROR"] == 1
        assert bridge.check_file_watch("watch-utf16")
        if session.watch_task:
            session.watch_task.result(10)
        with path.open("ab") as writer:
            writer.write(_encode("2026-12-14 10:00:01 INFO 新行\n", "utf-16-le"))
        assert bridge.check_file_watch("watch-utf16")
        if session.watch_task:
            session.watch_task.result(10)
        assert len(session.line_offsets) == 2
        rows = json.loads(bridge.read_processed_lines("watch-utf16", 1, 1))
        assert rows[0]["content"].strip() == "2026-12-14 10:00:01 INFO 新行"
        updated_stats = json.loads(bridge.get_log_level_stats("watch-utf16"))
        assert updated_stats["ERROR"] == 1
        assert updated_stats["INFO"] == 1
    finally:
        bridge.close_file("watch-utf16")


def test_watch_replace_redetects_encoding_when_auto(tmp_path):
    path = tmp_path / "watch-replace.log"
    path.write_bytes(
        _encode("2026-12-14 10:00:00 ERROR 错误 中文日志 用户登录失败 旧行\n", "gbk")
    )
    bridge = FileBridge()
    try:
        session, _ = _open_file(bridge, "watch-replace", path)
        assert session.encoding == "gbk"
        assert bridge.check_file_watch("watch-replace")
        if session.watch_task:
            session.watch_task.result(10)
        path.write_bytes(
            _encode("2026-12-14 10:00:01 INFO 替换后中文\n", "utf-16-be", bom=True)
        )
        assert bridge.check_file_watch("watch-replace")
        if session.watch_task:
            session.watch_task.result(10)
        assert session.encoding == "utf-16-be"
        rows = json.loads(bridge.read_processed_lines("watch-replace", 0, 1))
        assert rows[0]["content"].strip() == "2026-12-14 10:00:01 INFO 替换后中文"
    finally:
        bridge.close_file("watch-replace")


def test_watch_replace_keeps_manual_encoding_override(tmp_path):
    path = tmp_path / "watch-manual.log"
    path.write_bytes(b"2026-12-14 10:00:00 ERROR old line\n")
    bridge = FileBridge()
    try:
        session, _ = _open_file(bridge, "watch-manual", path)
        assert bridge.set_file_encoding("watch-manual", "gbk") is True
        assert bridge.check_file_watch("watch-manual")
        if session.watch_task:
            session.watch_task.result(10)
        path.write_bytes(_encode("2026-12-14 10:00:01 INFO 手动覆盖\n", "gbk"))
        assert bridge.check_file_watch("watch-manual")
        if session.watch_task:
            session.watch_task.result(10)
        assert session.encoding == "gbk"
        rows = json.loads(bridge.read_processed_lines("watch-manual", 0, 1))
        assert rows[0]["content"].strip() == "2026-12-14 10:00:01 INFO 手动覆盖"
    finally:
        bridge.close_file("watch-manual")

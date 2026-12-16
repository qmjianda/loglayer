"""compressed-log-reading 集成验收测试。

验证 .gz 解压会话的展示路径/内容读取/编码/JSON/搜索统计/书签恢复与监视降级。
"""

from __future__ import annotations

import gzip
import json
import os
import threading
import time
from pathlib import Path

from loglayer.bridge import FileBridge


def _write_gz(path: Path, data: bytes) -> None:
    with gzip.open(path, "wb") as handle:
        handle.write(data)


def _open_and_wait(bridge, file_id, path, encoding=None):
    loaded = threading.Event()
    payload: dict = {}

    def on_loaded(fid, info):
        if fid == file_id:
            payload.update(json.loads(info))
            loaded.set()

    bridge.fileLoaded.connect(on_loaded)
    try:
        assert bridge.open_file(file_id, str(path), encoding) is True
        assert loaded.wait(5), "fileLoaded timeout"
        session = bridge._sessions[file_id]
        worker = session.workers.get("indexing")
        if worker:
            worker.wait(5)
        return session, payload
    finally:
        bridge.fileLoaded.disconnect(on_loaded)


def test_open_gzip_reads_lines_and_reports_original_path(tmp_path):
    lines = [
        "2026-01-01 10:00:00 ERROR boom",
        "INFO ok",
        "WARN slow",
        "DEBUG trace",
    ]
    data = ("\n".join(lines) + "\n").encode("utf-8")
    gz_path = tmp_path / "app.log.gz"
    _write_gz(gz_path, data)
    bridge = FileBridge()
    try:
        session, info = _open_and_wait(bridge, "gz1", gz_path)

        assert session.compressed is True
        assert Path(session.source_path).resolve() == gz_path.resolve()
        assert Path(session.path).resolve() != gz_path.resolve()
        assert Path(session.path).is_file()
        assert str(tmp_path / ".loglayer" / "decompressed") in session.path
        assert info["path"] == session.source_path
        assert info["name"] == "app.log.gz"
        assert info["lineCount"] == 4
        assert info["size"] == len(data)

        rows = json.loads(bridge.read_processed_lines("gz1", 0, 4))
        assert [row["content"].strip() for row in rows] == lines
        assert gz_path.read_bytes()[:2] == b"\x1f\x8b"
    finally:
        bridge.close_file("gz1")


def test_gzip_json_metadata_and_gbk_decoding(tmp_path):
    json_gz = tmp_path / "struct.jsonl.gz"
    json_text = (
        '{"level":"INFO","msg":"ok","user":{"id":1}}\n'
        '{"level":"ERROR","msg":"bad","user":{"id":2}}\n'
    )
    _write_gz(json_gz, json_text.encode("utf-8"))
    gbk_gz = tmp_path / "gbk.log.gz"
    gbk_text = "错误 中文日志 用户登录失败\n"
    _write_gz(gbk_gz, gbk_text.encode("gbk"))
    bridge = FileBridge()
    try:
        session, info = _open_and_wait(bridge, "json-gz", json_gz)
        assert info["jsonLines"] is True
        assert "user.id" in info["jsonFieldPaths"]
        assert set(info["jsonFieldValues"]["level"]) == {"INFO", "ERROR"}
        rows = json.loads(bridge.read_processed_lines("json-gz", 0, 2))
        assert json.loads(rows[1]["content"])["level"] == "ERROR"
        assert session.compressed is True

        gbk_session, gbk_info = _open_and_wait(
            bridge, "gbk-gz", gbk_gz, encoding="gbk"
        )
        assert gbk_session.encoding == "gbk"
        assert gbk_info["encoding"] == "gbk"
        gbk_rows = json.loads(bridge.read_processed_lines("gbk-gz", 0, 1))
        assert "错误 中文日志" in gbk_rows[0]["content"]
        assert "\ufffd" not in gbk_rows[0]["content"]
    finally:
        bridge.close_file("json-gz")
        bridge.close_file("gbk-gz")


def test_gzip_search_and_level_stats_use_decompressed_content(tmp_path):
    gz_path = tmp_path / "search.log.gz"
    text = "ERROR database down\nINFO starting\nWARN retry\nERROR second failure\n"
    _write_gz(gz_path, text.encode("utf-8"))
    bridge = FileBridge()
    try:
        session, _info = _open_and_wait(bridge, "gz-search", gz_path)

        assert bridge.search_ripgrep("gz-search", "database", mode="highlight")
        worker = session.workers.get("pipeline")
        if worker:
            worker.wait(5)
        assert session.search_matches is not None
        assert list(session.search_matches) == [0]

        stats = json.loads(bridge.get_log_level_stats("gz-search"))
        assert stats["ERROR"] == 2
        assert stats["WARN"] == 1
        assert stats["INFO"] == 1
    finally:
        bridge.close_file("gz-search")


def test_gzip_bookmarks_restore_after_reopen(tmp_path):
    gz_path = tmp_path / "book.log.gz"
    _write_gz(gz_path, b"line0\nline1\nline2\n")
    bridge = FileBridge()
    try:
        _open_and_wait(bridge, "gz-bm", gz_path)
        assert json.loads(bridge.toggle_bookmark("gz-bm", 1)) == {"1": ""}
        assert json.loads(bridge.update_bookmark_comment("gz-bm", 1, "check this")) == {
            "1": "check this"
        }
        bridge.close_file("gz-bm")
        assert "gz-bm" not in bridge._sessions

        _open_and_wait(bridge, "gz-bm", gz_path)
        restored = json.loads(bridge.get_bookmarks("gz-bm"))
        assert restored == {"1": "check this"}
    finally:
        bridge.close_file("gz-bm")


def test_gzip_watch_unavailable_and_plain_watch_still_works(tmp_path):
    gz_path = tmp_path / "watch.log.gz"
    _write_gz(gz_path, b"one\ntwo\n")
    plain_path = tmp_path / "plain.log"
    plain_path.write_bytes(b"alpha\n")
    bridge = FileBridge()
    try:
        _open_and_wait(bridge, "gz-watch", gz_path)
        status = bridge.check_file_watch("gz-watch")
        assert status["state"] == "unavailable"
        assert bridge._sessions["gz-watch"].watch_task is None
        assert bridge._sessions["gz-watch"].watch_reader is None

        _open_and_wait(bridge, "plain-watch", plain_path)
        plain_status = bridge.check_file_watch("plain-watch")
        assert plain_status["state"] in ("ready", "updating")
        task = bridge._sessions["plain-watch"].watch_task
        if task:
            task.result(5)
    finally:
        bridge.close_file("gz-watch")
        bridge.close_file("plain-watch")


def test_corrupt_gzip_open_returns_false_without_session(tmp_path):
    bad_path = tmp_path / "bad.log.gz"
    bad_path.write_bytes(b"this is not gzip")
    bridge = FileBridge()
    try:
        assert bridge.open_file("bad-gz", str(bad_path)) is False
        assert "bad-gz" not in bridge._sessions
    finally:
        bridge.close_file("bad-gz")


def test_gzip_reopen_after_source_change_reads_new_content(tmp_path):
    gz_path = tmp_path / "grow.log.gz"
    _write_gz(gz_path, b"first\n")
    bridge = FileBridge()
    try:
        session, _info = _open_and_wait(bridge, "gz-grow", gz_path)
        assert len(session.line_offsets) == 1
        bridge.close_file("gz-grow")

        _write_gz(gz_path, b"first\nsecond\n")
        future = time.time() + 5
        os.utime(gz_path, (future, future))
        session2, info2 = _open_and_wait(bridge, "gz-grow", gz_path)
        assert info2["lineCount"] == 2
        rows = json.loads(bridge.read_processed_lines("gz-grow", 0, 2))
        assert [row["content"].strip() for row in rows] == ["first", "second"]
        assert len(session2.line_offsets) == 2
    finally:
        bridge.close_file("gz-grow")

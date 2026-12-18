"""open_file 失败路径副作用验收测试：非法目标不得切换工作区或创建 .loglayer。"""

import os
import threading

from loglayer.bridge import FileBridge


def test_open_directory_does_not_switch_workspace_or_create_logdir(tmp_path):
    target = tmp_path / "dir_target"
    target.mkdir()
    bridge = FileBridge()
    try:
        assert bridge.open_file("dir", str(target)) is False
        assert bridge._workspace_dir is None
        assert not (tmp_path / ".loglayer").exists()
    finally:
        bridge.close_file("dir")


def test_open_empty_path_in_cwd_is_directory_and_side_effect_free(tmp_path, monkeypatch):
    tmp_path.mkdir(exist_ok=True)
    monkeypatch.chdir(tmp_path)
    bridge = FileBridge()
    try:
        assert bridge.open_file("empty", "") is False
        assert bridge._workspace_dir is None
        assert not (tmp_path.parent / ".loglayer").exists()
    finally:
        bridge.close_file("empty")


def test_open_file_invalid_encoding_does_not_switch_workspace(tmp_path):
    path = tmp_path / "valid.log"
    path.write_text("hello\n", encoding="utf-8")
    bridge = FileBridge()
    try:
        assert bridge.open_file("bad-encoding", str(path), encoding="definitely-invalid") is False
        assert bridge._workspace_dir is None
        assert not (tmp_path / ".loglayer").exists()
    finally:
        bridge.close_file("bad-encoding")


def test_open_corrupt_gzip_does_not_switch_workspace_or_create_logdir(tmp_path):
    bad = tmp_path / "bad.log.gz"
    bad.write_bytes(b"not a gzip payload")
    bridge = FileBridge()
    try:
        assert bridge.open_file("bad-gz", str(bad)) is False
        assert bridge._workspace_dir is None
        assert not (tmp_path / ".loglayer").exists()
    finally:
        bridge.close_file("bad-gz")


def test_open_valid_gzip_switches_workspace_and_loads(tmp_path):
    import gzip
    import json

    path = tmp_path / "valid.log.gz"
    with gzip.open(path, "wb") as handle:
        handle.write(b"alpha\nbeta\n")
    bridge = FileBridge()
    loaded = threading.Event()
    payloads = {}

    def on_loaded(fid, payload):
        if fid == "gz":
            payloads["info"] = json.loads(payload)
            loaded.set()

    bridge.fileLoaded.connect(on_loaded)
    try:
        assert bridge.open_file("gz", str(path)) is True
        assert loaded.wait(10)
        assert payloads["info"]["lineCount"] == 2
        assert bridge._workspace_dir == str(tmp_path)
    finally:
        bridge.fileLoaded.disconnect(on_loaded)
        bridge.close_file("gz")


def test_open_valid_gzip_invalid_encoding_leaves_no_logdir(tmp_path):
    import gzip

    path = tmp_path / "valid.log.gz"
    with gzip.open(path, "wb") as handle:
        handle.write(b"hello\n")
    bridge = FileBridge()
    try:
        assert bridge.open_file("gz-bad-enc", str(path), encoding="definitely-invalid") is False
        assert bridge._workspace_dir is None
        assert not (tmp_path / ".loglayer").exists()
    finally:
        bridge.close_file("gz-bad-enc")

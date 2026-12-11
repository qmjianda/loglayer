"""工作区目录遍历隐藏内部 .loglayer。"""

import os
import sys

sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "backend"))

from loglayer.bridge.utils import get_directory_contents, get_log_files_recursive


def test_directory_contents_hides_internal_loglayer(tmp_path):
    (tmp_path / ".loglayer").mkdir()
    (tmp_path / ".loglayer" / "workspace.db").write_text("x")
    (tmp_path / "app.log").write_text("line\n")
    names = [item["name"] for item in get_directory_contents(str(tmp_path))]
    assert ".loglayer" not in names
    assert "app.log" in names


def test_recursive_log_files_hides_internal_loglayer(tmp_path):
    (tmp_path / ".loglayer").mkdir()
    (tmp_path / ".loglayer" / "state.json").write_text("{}")
    (tmp_path / "app.log").write_text("line\n")
    paths = [item["path"] for item in get_log_files_recursive(str(tmp_path))]
    assert all(".loglayer" not in path for path in paths)
    assert any(path.endswith("app.log") for path in paths)

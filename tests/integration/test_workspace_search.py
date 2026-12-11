import json
import threading

import pytest


@pytest.fixture
def workspace(bridge, tmp_path):
    root = tmp_path / "ws"
    (root / "nested").mkdir(parents=True)
    (root / "a.log").write_text("INFO boot\nERROR first\n", encoding="utf-8")
    (root / "nested" / "b.log").write_text("error second\nWARN third\n", encoding="utf-8")
    return root


def test_workspace_search_groups_files_and_options(bridge, workspace):
    result = bridge.search_workspace(str(workspace), "error")
    assert result["total"] == 2
    assert result["truncated"] is False
    assert {entry["name"] for entry in result["files"]} == {"a.log", "b.log"}
    for entry in result["files"]:
        assert entry["matches"]
        assert entry["matches"][0]["line"] >= 1

    case_sensitive = bridge.search_workspace(str(workspace), "error", case_sensitive=True)
    assert case_sensitive["total"] == 1
    assert case_sensitive["files"][0]["name"] == "b.log"

    regex = bridge.search_workspace(str(workspace), r"ERR\w+", regex=True, case_sensitive=True)
    assert regex["total"] == 1
    assert regex["files"][0]["name"] == "a.log"

    whole = bridge.search_workspace(str(workspace), "error", whole_word=True)
    assert whole["total"] == 2


def test_workspace_search_excludes_default_noise_dirs(bridge, tmp_path):
    """默认排除 node_modules/dist/build 等目录，避免搜索噪音与无谓遍历。"""
    root = tmp_path / "ws"
    (root / "node_modules").mkdir(parents=True)
    (root / "sub" / "node_modules").mkdir(parents=True)
    (root / "dist").mkdir()
    (root / "sub" / "dist").mkdir()
    (root / "app.log").write_text("ERROR keep\n", encoding="utf-8")
    (root / "sub" / "app.log").write_text("ERROR keep nested\n", encoding="utf-8")
    (root / "node_modules" / "a.log").write_text("ERROR noise\n", encoding="utf-8")
    (root / "sub" / "node_modules" / "b.log").write_text("ERROR noise\n", encoding="utf-8")
    (root / "dist" / "c.log").write_text("ERROR noise\n", encoding="utf-8")
    (root / "sub" / "dist" / "d.log").write_text("ERROR noise\n", encoding="utf-8")

    result = bridge.search_workspace(str(root), "ERROR", case_sensitive=True)
    assert result["total"] == 2
    assert {entry["path"] for entry in result["files"]} == {
        str(root / "app.log"),
        str(root / "sub" / "app.log"),
    }


def test_workspace_search_includes_gitignored_logs(bridge, tmp_path):
    """日志常被 .gitignore 排除；工作区搜索不应静默跳过这些文件。"""
    root = tmp_path / "repo"
    root.mkdir()
    # 空 .git 目录即可让 ripgrep 按 Git 仓库应用 .gitignore
    (root / ".git").mkdir()
    (root / ".gitignore").write_text("*.log\n", encoding="utf-8")
    (root / "app.log").write_text("ERROR hidden by gitignore\n", encoding="utf-8")

    result = bridge.search_workspace(str(root), "ERROR", case_sensitive=True)
    assert result["total"] == 1
    assert {entry["name"] for entry in result["files"]} == {"app.log"}


def test_workspace_search_truncates_and_reports_errors(bridge, workspace):
    result = bridge.search_workspace(str(workspace), "i", max_results=2)
    assert result["total"] == 2
    assert result["truncated"] is True
    assert bridge.search_workspace(str(workspace / "missing"), "x")["error"]


def test_workspace_search_invalid_regex_returns_error(bridge, workspace):
    result = bridge.search_workspace(str(workspace), "[", regex=True)
    assert result.get("error")
    assert result["total"] == 0
    assert "regex" in result["error"].lower() or "正则" in result["error"]


def test_workspace_search_literal_query_starting_with_dash(bridge, workspace):
    path = workspace / "dash.log"
    path.write_text("-ERROR hit\nERROR miss\n", encoding="utf-8")
    result = bridge.search_workspace(str(workspace), "-ERROR", case_sensitive=True)
    assert result["total"] == 1
    assert result["files"][0]["name"] == "dash.log"
    assert result["files"][0]["matches"][0]["line"] == 1


def test_workspace_search_handles_colons_in_path_and_content(bridge, workspace):
    path = workspace / "part:1.log"
    path.write_text("12:ERROR at 12:30\n", encoding="utf-8")
    result = bridge.search_workspace(str(workspace), "12:30", case_sensitive=True)
    assert result["total"] == 1
    entry = result["files"][0]
    assert entry["path"].endswith("part:1.log")
    assert entry["matches"][0]["line"] == 1
    assert entry["matches"][0]["content"] == "12:ERROR at 12:30"


@pytest.fixture
def opened_file(bridge, tmp_path):
    path = tmp_path / "export.log"
    path.write_text("INFO one\nERROR keep\nINFO two\n", encoding="utf-8")
    loaded = threading.Event()
    bridge.fileLoaded.connect(lambda *_: loaded.set())
    assert bridge.open_file("export", str(path))
    assert loaded.wait(5)
    worker = bridge._sessions["export"].workers.get("indexing")
    if worker:
        worker.wait(5)
    yield path
    bridge.close_file("export")


def _wait_pipeline(bridge):
    worker = bridge._sessions["export"].workers.get("pipeline")
    if worker:
        worker.wait(5)


def test_export_visible_content_formats(bridge, opened_file):
    assert bridge.search_ripgrep("export", "ERROR", mode="filter")
    _wait_pipeline(bridge)
    for format in ("txt", "json", "csv"):
        result = bridge.export_visible_content("export", format, True)
        assert result["filename"].endswith(f".{format}")
        assert result["truncated"] is False
        assert "ERROR keep" in result["content"]
        assert "INFO one" not in result["content"]
        if format == "json":
            payload = json.loads(result["content"])
            assert payload["total_lines"] == 1
            assert payload["lines"][0]["content"] == "ERROR keep"
    assert bridge.export_visible_content("missing", "txt")["error"]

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


def test_workspace_search_truncates_and_reports_errors(bridge, workspace):
    result = bridge.search_workspace(str(workspace), "i", max_results=2)
    assert result["total"] == 2
    assert result["truncated"] is True
    assert bridge.search_workspace(str(workspace / "missing"), "x")["error"]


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

import pytest
from fastapi.testclient import TestClient
import json
import os
import sys

# Add backend to sys.path
sys.path.append(os.path.join(os.path.dirname(os.path.dirname(__file__)), "backend"))

from loglayer import __version__
from loglayer.cli import app, bridge

client = TestClient(app)


def test_api_platform():
    response = client.get("/api/platform")
    assert response.status_code == 200
    assert isinstance(response.json(), str)


def test_api_version():
    response = client.get("/api/version")
    assert response.status_code == 200
    body = response.json()
    assert body["version"] == __version__
    assert "os" in body


def test_api_layer_registry():
    response = client.get("/api/get_layer_registry")
    assert response.status_code == 200
    registry = response.json()
    assert isinstance(registry, list)
    # Check if some default layers are there
    types = [l["type"] for l in registry]
    assert "FILTER" in types
    assert "BOOKMARK" in types
    by_type = {item["type"]: item for item in registry}
    assert by_type["BOOKMARK"]["is_system_managed"] is True
    assert by_type["FILTER"]["is_system_managed"] is False


def test_api_open_file_not_found():
    # Test with non-existent file
    response = client.post(
        "/api/open_file",
        json={"file_id": "missing", "file_path": "/non/existent/path.log"},
    )
    # FileBridge handles internal error, usually returns some status
    # According to bridge.py, it prints error but what does it return?
    # In main.py: return bridge.open_file(...)
    # Let's check bridge.py open_file return value.
    assert response.status_code == 200
    assert response.json() is False  # Usually returns False on failure


def test_api_read_processed_lines_empty():
    # Test reading from an invalid file_id
    response = client.get(
        "/api/read_processed_lines",
        params={"file_id": "invalid", "start_line": 0, "count": 10},
    )
    assert response.status_code == 200
    assert response.json() == []


def test_api_encodings_and_encoding_switch(tmp_path):
    response = client.get("/api/encodings")
    assert response.status_code == 200
    ids = {item["id"] for item in response.json()}
    assert {"utf-8", "utf-16-le", "gbk", "gb18030"}.issubset(ids)

    path = tmp_path / "api-gbk.log"
    path.write_bytes("错误 中文日志 用户登录失败\n".encode("gbk"))
    file_id = "test-encoding-api"
    response = client.post(
        "/api/open_file",
        json={"file_id": file_id, "file_path": str(path), "encoding": "gbk"},
    )
    assert response.status_code == 200
    assert response.json() is True
    session = bridge._sessions[file_id]
    worker = session.workers.get("indexing")
    if worker:
        worker.wait(timeout=10)
    try:
        info = client.get("/api/file_info", params={"file_id": file_id}).json()
        assert info["encoding"] == "gbk"
        assert info["encodingSource"] == "user"

        response = client.post(
            "/api/set_file_encoding",
            json={"file_id": file_id, "encoding": "auto"},
        )
        assert response.json() is True
        assert session.encoding == "gbk"
        assert session.encoding_source == "detected"

        response = client.post(
            "/api/set_file_encoding",
            json={"file_id": file_id, "encoding": "not-a-real-encoding"},
        )
        assert response.json() is False
        assert session.encoding == "gbk"
    finally:
        bridge.close_file(file_id)


def test_api_json_lines_metadata(tmp_path):
    json_path = tmp_path / "api-json.jsonl"
    json_path.write_text(
        '{"level":"ERROR","message":"失败","user":{"id":1}}\n'
        '{"level":"INFO","message":"正常","user":{"id":2}}\n',
        encoding="utf-8",
    )
    plain_path = tmp_path / "api-plain.log"
    plain_path.write_text("INFO boot\n", encoding="utf-8")

    for file_id, path in (("api-json", json_path), ("api-plain", plain_path)):
        response = client.post(
            "/api/open_file",
            json={"file_id": file_id, "file_path": str(path)},
        )
        assert response.json() is True
        session = bridge._sessions[file_id]
        worker = session.workers.get("indexing")
        if worker:
            worker.wait(timeout=10)

    try:
        info = client.get("/api/file_info", params={"file_id": "api-json"}).json()
        assert info["jsonLines"] is True
        assert "user.id" in info["jsonFieldPaths"]
        assert "message" in info["jsonFieldPaths"]
        assert set(info["jsonFieldValues"]["level"]) == {"ERROR", "INFO"}
        assert info["jsonFieldValues"]["user.id"] == ["1", "2"]
        assert set(info["jsonFieldValues"]).issubset(set(info["jsonFieldPaths"]))

        plain = client.get("/api/file_info", params={"file_id": "api-plain"}).json()
        assert plain["jsonLines"] is False
        assert plain["jsonFieldPaths"] == []
        assert plain["jsonFieldValues"] == {}
    finally:
        bridge.close_file("api-json")
        bridge.close_file("api-plain")


def test_api_bookmark_endpoints(temp_log_file):
    file_id = "test-bookmark-file"

    # 1. Open the file first (synchronously for test)
    bridge.open_file(file_id, temp_log_file)

    # 2. Toggle bookmark
    response = client.post(
        "/api/toggle_bookmark", json={"file_id": file_id, "line_index": 2}
    )
    assert response.status_code == 200
    bookmarks = response.json()
    assert "2" in bookmarks

    # 3. Get bookmarks
    response = client.get(f"/api/get_bookmarks?file_id={file_id}")
    assert response.status_code == 200
    assert "2" in response.json()

    # 4. Clear bookmarks
    response = client.post("/api/clear_bookmarks", json={"file_id": file_id})
    assert response.status_code == 200
    assert response.json() == {}

    # Cleanup session
    bridge.close_file(file_id)

    # Give time for file to be released on Windows
    import time

    time.sleep(0.1)

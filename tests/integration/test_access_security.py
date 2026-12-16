"""local-access-security 集成验收测试。

验证 API/WebSocket 令牌鉴权、只读模式与允许根目录白名单的端到端行为。
"""

from __future__ import annotations

import threading

import pytest
from fastapi.testclient import TestClient
from starlette.websockets import WebSocketDisconnect

from loglayer import cli as main
from loglayer.access import AccessPolicy


def _client(monkeypatch, policy):
    monkeypatch.setattr(main.app.state, "access_policy", policy)
    return TestClient(main.app)


def test_api_requires_valid_bearer_token(monkeypatch):
    client = _client(monkeypatch, AccessPolicy(token="secret-token"))

    assert client.get("/api/encodings").status_code == 401
    wrong = client.get("/api/encodings", headers={"Authorization": "Bearer wrong"})
    assert wrong.status_code == 401
    ok = client.get("/api/encodings", headers={"Authorization": "Bearer secret-token"})
    assert ok.status_code == 200
    assert isinstance(ok.json(), list)

    version = client.get("/api/version")
    assert version.status_code == 200
    assert "version" in version.json()
    sync = client.post("/api/sync_all", json={"file_id": "x", "layers_json": "[]"})
    assert sync.status_code == 401


def test_websocket_rejects_invalid_token_with_1008(monkeypatch):
    client = _client(monkeypatch, AccessPolicy(token="secret-token"))

    with pytest.raises(WebSocketDisconnect) as wrong_exc:
        with client.websocket_connect("/ws?token=wrong"):
            pass
    assert wrong_exc.value.code == 1008

    with pytest.raises(WebSocketDisconnect) as missing_exc:
        with client.websocket_connect("/ws"):
            pass
    assert missing_exc.value.code == 1008

    with client.websocket_connect("/ws?token=secret-token") as websocket:
        websocket.send_text("ping")


def test_read_only_blocks_mutating_endpoints(monkeypatch, tmp_path):
    client = _client(monkeypatch, AccessPolicy(read_only=True))
    output = tmp_path / "export.txt"

    response = client.post(
        "/api/export_logs",
        json={"file_id": "missing", "output_path": str(output), "format": "txt"},
    )
    assert response.status_code == 403
    assert not output.exists()

    mutations = [
        ("PUT", "/api/workspace/state", {"folder_path": str(tmp_path), "key": "k", "value": "v"}),
        ("PUT", "/api/workspace/files", {"folder_path": str(tmp_path), "files": []}),
        ("POST", "/api/workspace/files/remove", {"folder_path": str(tmp_path), "path": "a.log"}),
        ("POST", "/api/save_workspace_config", {"folder_path": str(tmp_path), "config_json": "{}"}),
        ("POST", "/api/toggle_bookmark", {"file_id": "x", "line_index": 1}),
        ("POST", "/api/clear_bookmarks", {"file_id": "x"}),
        ("POST", "/api/update_bookmark_comment", {"file_id": "x", "line_index": 1, "comment": "c"}),
        ("POST", "/api/cache_config", {"cache_size_mb": 1024}),
        ("POST", "/api/cache/clear", None),
    ]
    for method, path, payload in mutations:
        response = client.request(method, path, json=payload)
        assert response.status_code == 403, f"{method} {path} should be read-only"

    assert client.get("/api/version").status_code == 200
    assert client.get("/api/encodings").status_code == 200
    sync = client.post("/api/sync_all", json={"file_id": "missing", "layers_json": "[]"})
    assert sync.status_code != 403


def test_allowed_roots_blocks_outside_and_allows_inside(bridge, tmp_path, monkeypatch):
    monkeypatch.setattr(main, "bridge", bridge)
    root = tmp_path / "root"
    root.mkdir()
    outside = tmp_path / "outside.log"
    outside.write_text("secret\n", encoding="utf-8")
    inside = root / "inside.log"
    inside.write_text("hello\n", encoding="utf-8")
    client = _client(monkeypatch, AccessPolicy(allowed_roots=(str(root),)))

    rejected = client.post(
        "/api/open_file", json={"file_id": "outside", "file_path": str(outside)}
    )
    assert rejected.status_code == 403
    assert "outside" not in bridge._sessions

    assert (
        client.post("/api/list_directory", json={"path": str(tmp_path)}).status_code
        == 403
    )
    assert (
        client.get("/api/list_logs_in_folder", params={"folder_path": str(tmp_path)}).status_code
        == 403
    )
    assert (
        client.post(
            "/api/search_workspace", json={"root": str(tmp_path), "query": "secret"}
        ).status_code
        == 403
    )
    assert (
        client.post(
            "/api/export_logs",
            json={
                "file_id": "x",
                "output_path": str(tmp_path / "out.txt"),
                "format": "txt",
            },
        ).status_code
        == 403
    )
    assert (
        client.get(
            "/api/workspace/state", params={"key": "k", "folder_path": str(tmp_path)}
        ).status_code
        == 403
    )

    loaded = threading.Event()

    def on_loaded(file_id, _info):
        if file_id == "inside":
            loaded.set()

    bridge.fileLoaded.connect(on_loaded)
    try:
        accepted = client.post(
            "/api/open_file", json={"file_id": "inside", "file_path": str(inside)}
        )
        assert accepted.status_code == 200
        assert accepted.json() is True
        assert loaded.wait(5)
        worker = bridge._sessions["inside"].workers.get("indexing")
        if worker:
            worker.wait(5)
    finally:
        bridge.fileLoaded.disconnect(on_loaded)
        bridge.close_file("inside")


def test_allowed_roots_blocks_symlink_escape(bridge, tmp_path, monkeypatch):
    monkeypatch.setattr(main, "bridge", bridge)
    root = tmp_path / "root"
    root.mkdir()
    secret = tmp_path / "secret.log"
    secret.write_text("secret\n", encoding="utf-8")
    link = root / "escape.log"
    try:
        link.symlink_to(secret)
    except (OSError, NotImplementedError):
        pytest.skip("symlink unavailable")
    client = _client(monkeypatch, AccessPolicy(allowed_roots=(str(root),)))

    rejected = client.post(
        "/api/open_file", json={"file_id": "escape", "file_path": str(link)}
    )
    assert rejected.status_code == 403
    assert "escape" not in bridge._sessions


def test_unrestricted_policy_allows_outside_file(bridge, tmp_path, monkeypatch):
    monkeypatch.setattr(main, "bridge", bridge)
    log_file = tmp_path / "free.log"
    log_file.write_text("free\n", encoding="utf-8")
    client = _client(monkeypatch, AccessPolicy())

    loaded = threading.Event()

    def on_loaded(file_id, _info):
        if file_id == "free":
            loaded.set()

    bridge.fileLoaded.connect(on_loaded)
    try:
        response = client.post(
            "/api/open_file", json={"file_id": "free", "file_path": str(log_file)}
        )
        assert response.status_code == 200
        assert response.json() is True
        assert loaded.wait(5)
        worker = bridge._sessions["free"].workers.get("indexing")
        if worker:
            worker.wait(5)
    finally:
        bridge.fileLoaded.disconnect(on_loaded)
        bridge.close_file("free")

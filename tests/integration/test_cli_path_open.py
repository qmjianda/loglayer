"""CLI 路径参数（文件/文件夹）与已有实例转发验收测试。

追溯 OpenSpec: fix-cli-path-open -> "CLI 文件与文件夹路径参数生效" /
"启动就绪握手不丢失 CLI 路径事件"
"""

from __future__ import annotations

import json
import urllib.error
import urllib.request

import pytest
from fastapi.testclient import TestClient

from loglayer import cli as main
from loglayer.access import AccessPolicy
from loglayer.cli import cli_file_id


class DummyConnection:
    def __init__(self) -> None:
        self.messages: list[dict] = []

    async def send_json(self, message: dict) -> None:
        self.messages.append(message)


@pytest.fixture()
def isolated_cli(bridge, monkeypatch):
    """隔离 cli 模块的 bridge、访问策略、待处理队列与 WS 连接集合。"""
    monkeypatch.setattr(main, "bridge", bridge)
    main.app.state.access_policy = AccessPolicy()
    main._take_pending_cli_paths()
    previous_connections = list(main.manager.active_connections)
    main.manager.active_connections.clear()
    try:
        yield bridge
    finally:
        main._take_pending_cli_paths()
        main.manager.active_connections[:] = previous_connections
        for file_id in list(bridge._sessions.keys()):
            try:
                bridge.close_file(file_id)
            except Exception:
                pass


def test_normalize_cli_paths_resolves_dedupes_and_warns_missing(tmp_path, monkeypatch, capsys):
    a = tmp_path / "a.log"
    b = tmp_path / "b.log"
    a.write_text("a\n", encoding="utf-8")
    b.write_text("b\n", encoding="utf-8")
    monkeypatch.chdir(tmp_path)

    paths = main.normalize_cli_paths(["a.log", "./a.log", "missing.log", str(b)])

    assert paths == [str(a), str(b)]
    out = capsys.readouterr().out
    assert "missing.log" in out
    assert "not found" in out.lower()


def test_cli_open_paths_queues_until_ready_then_opens_all_files_and_folder(
    isolated_cli, tmp_path
):
    bridge = isolated_cli
    a = tmp_path / "a.log"
    b = tmp_path / "b.log"
    folder = tmp_path / "workspace"
    folder.mkdir()
    a.write_text("alpha\n", encoding="utf-8")
    b.write_text("beta\n", encoding="utf-8")

    client = TestClient(main.app)
    response = client.post(
        "/api/cli/open_paths",
        json={"paths": [str(a), str(b), str(folder)]},
    )
    assert response.status_code == 200
    assert response.json()["dispatched"] is False
    assert bridge._sessions == {}

    workspace_events: list[str] = []
    bridge.workspaceOpened.connect(workspace_events.append)
    try:
        assert client.post("/api/ready").status_code == 200
    finally:
        bridge.workspaceOpened.disconnect(workspace_events.append)

    assert str(a) in [s.path for s in bridge._sessions.values()]
    assert str(b) in [s.path for s in bridge._sessions.values()]
    assert bridge._workspace_dir == str(folder)
    assert workspace_events == [str(folder)]

    # 队列已消费：再次 ready（页面刷新）不重复打开/触发
    reopened: list[str] = []
    bridge.fileLoaded.connect(reopened.append)
    try:
        assert client.post("/api/ready").status_code == 200
    finally:
        bridge.fileLoaded.disconnect(reopened.append)
    assert reopened == []


def test_cli_open_paths_dispatches_immediately_when_frontend_connected(
    isolated_cli, tmp_path
):
    bridge = isolated_cli
    allowed = tmp_path / "allowed"
    outside = tmp_path / "outside"
    allowed.mkdir()
    outside.mkdir()
    inside_file = allowed / "inside.log"
    outside_file = outside / "outside.log"
    inside_file.write_text("inside\n", encoding="utf-8")
    outside_file.write_text("outside\n", encoding="utf-8")
    main.app.state.access_policy = AccessPolicy(allowed_roots=(str(allowed),))
    conn = DummyConnection()
    main.manager.active_connections.append(conn)

    client = TestClient(main.app)
    response = client.post(
        "/api/cli/open_paths",
        json={"paths": [str(inside_file), str(outside_file)]},
    )
    assert response.status_code == 200
    body = response.json()
    assert body["dispatched"] is True
    results = {item["path"]: item for item in body["results"]}
    assert results[str(inside_file)]["ok"] is True
    assert results[str(outside_file)]["ok"] is False
    assert results[str(outside_file)]["error"] == "outside_allowed_roots"
    assert list(bridge._sessions.keys()) == [cli_file_id(str(inside_file))]


def test_forward_cli_paths_posts_json_with_optional_token(monkeypatch):
    captured: dict = {}

    class FakeResponse:
        def __enter__(self):
            return self

        def __exit__(self, *args):
            return False

        def read(self):
            return json.dumps({"ok": True, "dispatched": True, "results": []}).encode("utf-8")

    def fake_urlopen(request, timeout=0):
        captured["url"] = request.full_url
        captured["headers"] = {k.lower(): v for k, v in request.header_items()}
        captured["body"] = json.loads(request.data.decode("utf-8"))
        return FakeResponse()

    monkeypatch.setattr(urllib.request, "urlopen", fake_urlopen)

    result = main.forward_cli_paths(12345, ["/tmp/a.log"], token="secret")

    assert result["ok"] is True
    assert captured["url"] == "http://127.0.0.1:12345/api/cli/open_paths"
    assert captured["headers"]["authorization"] == "Bearer secret"
    assert captured["body"] == {"paths": ["/tmp/a.log"]}


def test_forward_cli_paths_reports_unauthorized(monkeypatch, capsys):
    def fake_urlopen(request, timeout=0):
        raise urllib.error.HTTPError(request.full_url, 401, "Unauthorized", None, None)

    monkeypatch.setattr(urllib.request, "urlopen", fake_urlopen)

    result = main.forward_cli_paths(12345, ["/tmp/a.log"])

    assert result["ok"] is False
    assert result["error"] == "http_401"
    out = capsys.readouterr().out
    assert "401" in out
    assert "token" in out.lower()


def test_main_forwards_paths_to_running_instance(monkeypatch, tmp_path, capsys):
    log_file = tmp_path / "app.log"
    log_file.write_text("hello\n", encoding="utf-8")
    forwarded: dict = {}
    opened_urls: list[str] = []

    monkeypatch.setattr(main, "_port_in_use", lambda port: True)
    monkeypatch.setattr(main, "_is_loglayer_running", lambda port: True)

    def fake_forward(port, paths, token=None):
        forwarded.update({"port": port, "paths": paths, "token": token})
        return {"ok": True, "dispatched": True, "results": []}

    monkeypatch.setattr(main, "forward_cli_paths", fake_forward)
    monkeypatch.setattr(main.webbrowser, "open", opened_urls.append)
    monkeypatch.setattr(
        "sys.argv", ["loglayer", str(log_file), "--token", "secret-token"]
    )

    main.main()

    assert forwarded["port"] == 12345
    assert forwarded["paths"] == [str(log_file)]
    assert forwarded["token"] == "secret-token"
    assert opened_urls and "token=secret-token" in opened_urls[0]
    out = capsys.readouterr().out
    assert "already running" in out
    assert "Forwarded" in out


def test_main_without_paths_still_opens_running_instance(monkeypatch):
    opened_urls: list[str] = []
    monkeypatch.setattr(main, "_port_in_use", lambda port: True)
    monkeypatch.setattr(main, "_is_loglayer_running", lambda port: True)
    monkeypatch.setattr(
        main,
        "forward_cli_paths",
        lambda *args, **kwargs: (_ for _ in ()).throw(AssertionError("should not forward")),
    )
    monkeypatch.setattr(main.webbrowser, "open", opened_urls.append)
    monkeypatch.setattr("sys.argv", ["loglayer", "--no-browser"])

    main.main()

    assert opened_urls == []


def test_cli_open_corrupt_gzip_failure_has_no_workspace_side_effects(isolated_cli, tmp_path):
    """CLI 打开损坏 gzip 失败时不得提前切换工作区或创建 .loglayer。"""
    bridge = isolated_cli
    bad = tmp_path / "bad.log.gz"
    bad.write_bytes(b"not a gzip payload")

    results = main.apply_cli_paths([str(bad)])

    assert len(results) == 1
    assert results[0]["path"] == str(bad)
    assert results[0]["kind"] == "file"
    assert results[0]["ok"] is False
    assert results[0]["error"] == "compressed_file_invalid"
    assert bridge._sessions == {}
    assert bridge._workspace_dir is None
    assert not (tmp_path / ".loglayer").exists()


def test_cli_open_valid_file_initializes_workspace_on_success(isolated_cli, tmp_path):
    """CLI 打开合法文件成功后才以其目录初始化工作区。"""
    bridge = isolated_cli
    good = tmp_path / "good.log"
    good.write_text("hello\n", encoding="utf-8")

    results = main.apply_cli_paths([str(good)])

    assert results == [{"path": str(good), "kind": "file", "ok": True}]
    assert cli_file_id(str(good)) in bridge._sessions
    assert bridge._workspace_dir == str(tmp_path)


def test_cli_open_file_keeps_existing_workspace(isolated_cli, tmp_path):
    """已有工作区时，CLI 打开其他目录文件不擅自切换当前工作区。"""
    bridge = isolated_cli
    ws = tmp_path / "ws"
    other = tmp_path / "other"
    ws.mkdir()
    other.mkdir()
    log = other / "a.log"
    log.write_text("hi\n", encoding="utf-8")
    bridge.set_workspace_dir(str(ws))

    results = main.apply_cli_paths([str(log)])

    assert results == [{"path": str(log), "kind": "file", "ok": True}]
    assert bridge._workspace_dir == str(ws)
    assert cli_file_id(str(log)) in bridge._sessions

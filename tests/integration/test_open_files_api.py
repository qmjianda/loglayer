"""GET /api/open_files 会话列表验收测试。"""

from __future__ import annotations

import threading

from fastapi.testclient import TestClient

from loglayer import cli as main


def test_open_files_endpoint_lists_current_sessions(bridge, tmp_path, monkeypatch):
    monkeypatch.setattr(main, "bridge", bridge)
    client = TestClient(main.app)
    first = tmp_path / "first.log"
    second = tmp_path / "second.log"
    first.write_text("alpha\n", encoding="utf-8")
    second.write_text("beta\n", encoding="utf-8")

    loaded = threading.Event()

    def on_loaded(file_id, _info):
        if file_id in ("a", "b"):
            loaded.set()

    bridge.fileLoaded.connect(on_loaded)
    try:
        assert bridge.open_file("a", str(first))
        assert bridge.open_file("b", str(second))
        assert loaded.wait(5)
        # 等待可能仍在进行的索引，避免关闭时与 worker 竞争
        for file_id in ("a", "b"):
            worker = bridge._sessions[file_id].workers.get("indexing")
            if worker:
                worker.wait(5)

        response = client.get("/api/open_files")
        assert response.status_code == 200
        assert sorted(response.json()["file_ids"]) == ["a", "b"]

        assert client.post("/api/close_file", json={"file_id": "a"}).status_code == 200
        response = client.get("/api/open_files")
        assert response.json() == {"file_ids": ["b"]}
    finally:
        bridge.fileLoaded.disconnect(on_loaded)
        bridge.close_file("a")
        bridge.close_file("b")

"""api-request-validation 集成验收测试。

验证写接口请求体缺失必填字段/类型错误返回 422、可选默认值兼容与 OpenAPI schema。
"""

from __future__ import annotations

import threading

from fastapi.testclient import TestClient

from loglayer import cli as main

BODY_ENDPOINTS = [
    (
        "/api/open_file",
        "post",
        {"file_id", "file_path", "encoding"},
        {"file_id", "file_path"},
    ),
    ("/api/set_file_encoding", "post", {"file_id", "encoding"}, {"file_id"}),
    (
        "/api/sync_all",
        "post",
        {"file_id", "layers_json", "search_json"},
        {"file_id", "layers_json"},
    ),
    (
        "/api/sync_layers",
        "post",
        {"file_id", "layers_json", "search_json"},
        {"file_id", "layers_json"},
    ),
    (
        "/api/sync_decorations",
        "post",
        {"file_id", "layers_json"},
        {"file_id", "layers_json"},
    ),
    (
        "/api/get_lines_by_indices",
        "post",
        {"file_id", "indices"},
        {"file_id", "indices"},
    ),
    (
        "/api/search_ripgrep",
        "post",
        {
            "file_id",
            "query",
            "regex",
            "case_sensitive",
            "whole_word",
            "mode",
        },
        {"file_id", "query"},
    ),
    (
        "/api/search_workspace",
        "post",
        {"root", "query", "regex", "case_sensitive", "whole_word", "max_results"},
        set(),
    ),
    ("/api/close_file", "post", {"file_id"}, {"file_id"}),
    ("/api/list_directory", "post", {"path"}, set()),
    (
        "/api/save_workspace_config",
        "post",
        {"folder_path", "config_json"},
        {"folder_path", "config_json"},
    ),
    ("/api/workspace/state", "put", {"folder_path", "key", "value"}, set()),
    ("/api/workspace/files", "put", {"folder_path", "files"}, set()),
    (
        "/api/workspace/files/remove",
        "post",
        {"folder_path", "path"},
        set(),
    ),
    ("/api/cache_config", "post", {"cache_size_mb"}, set()),
    ("/api/worker_config", "post", {"max_workers"}, set()),
    (
        "/api/toggle_bookmark",
        "post",
        {"file_id", "line_index"},
        {"file_id", "line_index"},
    ),
    ("/api/clear_bookmarks", "post", {"file_id"}, {"file_id"}),
    (
        "/api/update_bookmark_comment",
        "post",
        {"file_id", "line_index", "comment"},
        {"file_id", "line_index", "comment"},
    ),
    (
        "/api/export_logs",
        "post",
        {"file_id", "output_path", "format", "include_line_numbers"},
        {"file_id", "output_path"},
    ),
    (
        "/api/export_visible_content",
        "post",
        {"file_id", "format", "include_line_numbers"},
        set(),
    ),
    ("/api/check_file_watch", "post", {"file_id"}, {"file_id"}),
]


def _client():
    return TestClient(main.app)


def test_missing_required_field_returns_422():
    response = _client().post("/api/open_file", json={"file_path": "/tmp/x.log"})

    assert response.status_code == 422
    detail = response.json()["detail"]
    assert any("file_id" in str(item.get("loc", [])) for item in detail)


def test_wrong_type_fields_return_422():
    client = _client()

    assert (
        client.post(
            "/api/get_lines_by_indices",
            json={"file_id": "x", "indices": "not-a-list"},
        ).status_code
        == 422
    )
    assert (
        client.post(
            "/api/search_workspace",
            json={"root": "/tmp", "query": "x", "max_results": "abc"},
        ).status_code
        == 422
    )
    assert (
        client.post(
            "/api/update_bookmark_comment",
            json={"file_id": "x", "line_index": "abc", "comment": "c"},
        ).status_code
        == 422
    )
    assert (
        client.put(
            "/api/workspace/files", json={"files": "not-a-list"}
        ).status_code
        == 422
    )


def test_export_visible_content_defaults_keep_error_dict():
    response = _client().post(
        "/api/export_visible_content", json={"file_id": "missing"}
    )

    assert response.status_code == 200
    assert "error" in response.json()


def test_optional_fields_unknown_fields_and_valid_open(bridge, tmp_path, monkeypatch):
    monkeypatch.setattr(main, "bridge", bridge)
    log_file = tmp_path / "valid.log"
    log_file.write_text("hello\n", encoding="utf-8")
    loaded = threading.Event()

    def on_loaded(file_id, _info):
        if file_id == "valid":
            loaded.set()

    bridge.fileLoaded.connect(on_loaded)
    try:
        response = _client().post(
            "/api/open_file",
            json={
                "file_id": "valid",
                "file_path": str(log_file),
                "encoding": None,
                "extra_field": "ignored",
            },
        )
        assert response.status_code == 200
        assert response.json() is True
        assert loaded.wait(5)
        worker = bridge._sessions["valid"].workers.get("indexing")
        if worker:
            worker.wait(5)
    finally:
        bridge.fileLoaded.disconnect(on_loaded)
        bridge.close_file("valid")


def test_openapi_body_endpoints_use_typed_models():
    schema = _client().get("/openapi.json").json()
    problems: list[str] = []

    for path, method, expected_props, expected_required in BODY_ENDPOINTS:
        operation = schema["paths"][path][method]
        request_body = operation.get("requestBody")
        if not request_body:
            problems.append(f"{method} {path}: no requestBody")
            continue
        body_schema = request_body["content"]["application/json"]["schema"]
        ref = body_schema.get("$ref")
        if not ref:
            problems.append(f"{method} {path}: no model $ref ({body_schema})")
            continue
        model_name = ref.rsplit("/", 1)[-1]
        model = schema["components"]["schemas"][model_name]
        props = set(model.get("properties", {}))
        required = set(model.get("required", []))
        if not expected_props.issubset(props):
            problems.append(
                f"{method} {path}: missing props {sorted(expected_props - props)}"
            )
        if not expected_required.issubset(required):
            problems.append(
                f"{method} {path}: missing required {sorted(expected_required - required)}"
            )

    assert not problems, "\n".join(problems)

"""JSON 字段过滤图层与编码会话集成测试（structured-json-logs）。"""

import json
import os
import sys
import threading
from unittest import mock

import pytest

sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "backend"))

from loglayer.bridge import FileBridge  # noqa: E402
from loglayer.builtin.json_field import JsonFieldLayer  # noqa: E402
from loglayer.registry import RegistryFacade  # noqa: E402

JSON_LINES = [
    '{"level":"INFO","message":"启动","env":"prod","status":200}',
    '{"level":"ERROR","message":"数据库连接失败","env":"prod","user":{"id":42},"items":[{"id":"a"}]}',
    "not json line",
    '{"level":"WARN","message":"重试","env":"staging","user":{"id":7}}',
    "{broken json",
    '{"level":"ERROR","message":"再次失败","env":"prod","user":{"id":42}}',
    '{"level":"INFO","message":"完成","env":"prod","status":200}',
    '{"level":"INFO","message":"心跳","env":"prod","status":200}',
    '{"level":"INFO","message":"关闭","env":"prod","status":200}',
    '{"level":"INFO","message":"停止","env":"prod","status":200}',
]
TEXT = "\n".join(JSON_LINES) + "\n"


def _layer(**config) -> JsonFieldLayer:
    return JsonFieldLayer(config)


def _line(**data) -> str:
    return json.dumps(data, ensure_ascii=False)


def test_nested_field_and_array_index_lookup():
    nested = _layer(field="context.user.id", operator="equals", value="42")
    assert nested.filter_line(_line(context={"user": {"id": 42}})) is True
    assert nested.filter_line(_line(context={"user": {"id": "42"}})) is True
    assert nested.filter_line(_line(context={"user": {"id": 7}})) is False

    array = _layer(field="items.0.id", operator="equals", value="a")
    assert array.filter_line(_line(items=[{"id": "a"}])) is True
    assert array.filter_line(_line(items=[{"id": "b"}])) is False
    assert array.filter_line(_line(items=[])) is False


def test_equals_and_ignore_case():
    case_sensitive = _layer(field="level", operator="equals", value="ERROR")
    assert case_sensitive.filter_line(_line(level="ERROR")) is True
    assert case_sensitive.filter_line(_line(level="error")) is False

    ignore = _layer(
        field="level", operator="equals", value="error", ignoreCase=True
    )
    assert ignore.filter_line(_line(level="ERROR")) is True

    number = _layer(field="status", operator="equals", value="500")
    assert number.filter_line(_line(status=500)) is True
    assert number.filter_line(_line(status=404)) is False
    assert number.filter_line(_line(status="500")) is True


def test_contains_and_ignore_case():
    layer = _layer(field="message", operator="contains", value="连接")
    assert layer.filter_line(_line(message="数据库连接失败")) is True
    assert layer.filter_line(_line(message="启动完成")) is False
    # 非字符串字段不匹配 contains
    assert layer.filter_line(_line(message=123)) is False

    ignore = _layer(
        field="message", operator="contains", value="retry", ignoreCase=True
    )
    assert ignore.filter_line(_line(message="Retry later")) is True


def test_regex_and_non_string_field():
    layer = _layer(field="message", operator="regex", value=r"^db-\d+$")
    assert layer.filter_line(_line(message="db-123")) is True
    assert layer.filter_line(_line(message="x db-123")) is False
    assert layer.filter_line(_line(message=123)) is False

    # ignoreCase 仅影响 equals/contains，不影响 regex
    regex_ignore = _layer(
        field="message", operator="regex", value="DB", ignoreCase=True
    )
    assert regex_ignore.filter_line(_line(message="db")) is False


def test_exists_and_numeric_comparisons():
    exists = _layer(field="user.id", operator="exists")
    assert exists.filter_line(_line(user={"id": None})) is True
    assert exists.filter_line(_line(user={"id": 0})) is True
    assert exists.filter_line(_line(user={})) is False

    gt = _layer(field="latency", operator="gt", value="100")
    lt = _layer(field="latency", operator="lt", value="100")
    assert gt.filter_line(_line(latency=120)) is True
    assert gt.filter_line(_line(latency=100)) is False
    assert lt.filter_line(_line(latency=80)) is True
    # 数值比较仅作用于数值字段（bool 也不算数值）
    assert gt.filter_line(_line(latency="120")) is False
    assert gt.filter_line(_line(latency=True)) is False


def test_missing_field_invalid_json_and_non_json_do_not_match():
    layer = _layer(field="user.id", operator="equals", value="42")
    assert layer.filter_line('{"level":"INFO"}') is False
    assert layer.filter_line("not json at all") is False
    assert layer.filter_line("{broken json") is False
    assert layer.filter_line("[1, 2, 3]") is False
    assert layer.filter_line('"scalar"') is False

    for broken_config in (
        {"field": "", "operator": "equals", "value": "42"},
        {"field": "level", "operator": "regex", "value": "["},
        {"field": "latency", "operator": "gt", "value": "not-a-number"},
        {"field": "level", "operator": "unknown", "value": "x"},
    ):
        inactive = JsonFieldLayer(broken_config)
        # 无效配置是 no-op，不误伤整份日志
        assert inactive.filter_line("not json line") is True


def test_registry_exposes_json_field_layer():
    registry = RegistryFacade()
    entries = {item["type"]: item for item in registry.get_all_types()}
    entry = entries["JSON_FIELD"]

    assert entry["display_name"] == "JSON Lines 字段过滤"
    assert "JSON Lines" in entry["description"]
    assert entry["category"] == "filtering"
    assert entry["engine"] == "logic"
    names = [field["name"] for field in entry["ui_schema"]]
    assert names == ["field", "operator", "value", "ignoreCase"]
    operator = next(f for f in entry["ui_schema"] if f["name"] == "operator")
    assert [opt["value"] for opt in operator["options"]] == [
        "equals",
        "contains",
        "regex",
        "exists",
        "gt",
        "lt",
    ]


def _open_file(bridge, file_id, path, encoding=None, timeout=10):
    loaded = []
    event = threading.Event()

    def on_loaded(fid, payload):
        if fid == file_id:
            loaded.append(json.loads(payload))
            event.set()

    bridge.fileLoaded.connect(on_loaded)
    try:
        if encoding is None:
            ok = bridge.open_file(file_id, str(path))
        else:
            ok = bridge.open_file(file_id, str(path), encoding=encoding)
        assert ok
        assert event.wait(timeout), "fileLoaded 超时"
        session = bridge._sessions[file_id]
        worker = session.workers.get("indexing")
        if worker:
            worker.wait(timeout)
        return session, loaded[-1]
    finally:
        bridge.fileLoaded.disconnect(on_loaded)


def _sync_and_wait(bridge, file_id, layers, timeout=15):
    event = threading.Event()

    def on_finished(fid, *args):
        if fid == file_id:
            event.set()

    bridge.pipelineFinished.connect(on_finished)
    try:
        assert bridge.sync_layers(file_id, json.dumps(layers), "")
        assert event.wait(timeout), "pipelineFinished 超时"
    finally:
        bridge.pipelineFinished.disconnect(on_finished)


def _field_filter_layer(field, operator="equals", value="", **extra):
    return {
        "id": "json-field",
        "type": "JSON_FIELD",
        "name": "JSON 过滤",
        "enabled": True,
        "config": {
            "field": field,
            "operator": operator,
            "value": value,
            **extra,
        },
    }


def test_bridge_filters_json_field_and_removes_layer(tmp_path):
    path = tmp_path / "records.jsonl"
    path.write_text(TEXT, encoding="utf-8")
    bridge = FileBridge()
    try:
        session, payload = _open_file(bridge, "json-filter", path)
        assert payload["jsonLines"] is True
        assert "level" in payload["jsonFieldPaths"]
        assert "user.id" in payload["jsonFieldPaths"]
        assert set(payload["jsonFieldValues"]["level"]) == {"ERROR", "INFO", "WARN"}

        _sync_and_wait(
            bridge,
            "json-filter",
            [_field_filter_layer("user.id", "equals", "42")],
        )
        assert list(session.visible_indices) == [1, 5]

        _sync_and_wait(
            bridge,
            "json-filter",
            [_field_filter_layer("env", "contains", "prod")],
        )
        assert list(session.visible_indices) == [0, 1, 5, 6, 7, 8, 9]

        # 非 JSON 行与非法行被排除；移除图层后恢复全量视图
        _sync_and_wait(bridge, "json-filter", [])
        assert session.visible_indices is None
    finally:
        bridge.close_file("json-filter")


@pytest.mark.parametrize(
    ("encoding", "bom", "write_encoding"),
    [
        ("utf-8", b"", "utf-8"),
        ("gbk", b"", "gbk"),
        ("utf-16-le", b"\xff\xfe", "utf-16-le"),
    ],
)
def test_json_field_filter_matches_utf8_across_encodings(
    tmp_path, encoding, bom, write_encoding
):
    path = tmp_path / f"records-{encoding}.jsonl"
    path.write_bytes(bom + TEXT.encode(write_encoding))
    bridge = FileBridge()
    try:
        session, payload = _open_file(bridge, f"json-{encoding}", path)
        assert payload["jsonLines"] is True
        assert "user.id" in payload["jsonFieldPaths"]

        _sync_and_wait(
            bridge,
            f"json-{encoding}",
            [_field_filter_layer("message", "contains", "失败")],
        )
        assert list(session.visible_indices) == [1, 5]
    finally:
        bridge.close_file(f"json-{encoding}")


def test_plain_text_file_has_no_json_metadata(tmp_path):
    path = tmp_path / "plain.log"
    path.write_text("INFO boot\nERROR failure\nWARN slow\n", encoding="utf-8")
    bridge = FileBridge()
    try:
        _, payload = _open_file(bridge, "plain", path)
        assert payload["jsonLines"] is False
        assert payload["jsonFieldPaths"] == []
        assert payload["jsonFieldValues"] == {}
    finally:
        bridge.close_file("plain")


def test_filter_parses_each_line_once():
    layer = _layer(field="level", operator="equals", value="ERROR")
    lines = [_line(level="ERROR" if i % 10 == 0 else "INFO") for i in range(100)]

    calls = []
    original = json.loads

    def counting_loads(text, *args, **kwargs):
        calls.append(1)
        return original(text, *args, **kwargs)

    with mock.patch("loglayer.json_logs.json.loads", side_effect=counting_loads):
        matched = sum(1 for line in lines if layer.filter_line(line))

    assert matched == 10
    assert len(calls) == len(lines)

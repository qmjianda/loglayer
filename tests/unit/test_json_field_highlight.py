"""JSON 字段高亮渲染图层的注册与 schema 验收测试。"""

import os
import sys

sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "..", "backend"))

from loglayer.registry import LayerRegistry


def test_json_field_highlight_registered_as_rendering_layer():
    registry = LayerRegistry()
    entries = {item["type"]: item for item in registry.get_all_types()}
    entry = entries["JSON_FIELD_HIGHLIGHT"]

    assert entry["display_name"] == "JSON Lines 字段高亮"
    assert "JSON Lines" in entry["description"]
    assert entry["category"] == "rendering"
    assert entry["engine"] == "frontend"
    assert entry["icon"] == "json"
    assert entry["is_builtin"] is True
    assert entry["is_system_managed"] is False


def test_json_field_highlight_schema_fields_and_defaults():
    registry = LayerRegistry()
    entries = {item["type"]: item for item in registry.get_all_types()}
    entry = entries["JSON_FIELD_HIGHLIGHT"]
    fields = {field["name"]: field for field in entry["ui_schema"]}

    assert list(fields) == ["field", "operator", "value", "ignoreCase", "color", "opacity"]
    assert fields["operator"]["value"] == "equals"
    assert [option["value"] for option in fields["operator"]["options"]] == [
        "equals",
        "contains",
        "regex",
        "exists",
        "gt",
        "lt",
    ]
    assert fields["ignoreCase"]["value"] is False
    assert fields["color"]["value"] == "#ef4444"
    assert fields["opacity"]["value"] == 20
    assert fields["opacity"]["min"] == 5
    assert fields["opacity"]["max"] == 50


def test_json_field_highlight_is_rendering_category_only():
    registry = LayerRegistry()
    by_category = registry.get_types_by_category()
    rendering_types = {item["type"] for item in by_category["rendering"]}
    processing_types = {item["type"] for item in by_category["processing"]}

    assert "JSON_FIELD_HIGHLIGHT" in rendering_types
    assert "JSON_FIELD_HIGHLIGHT" not in processing_types

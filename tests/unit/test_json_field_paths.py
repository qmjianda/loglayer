"""JSON 字段路径字面点号键解析验收测试。"""

import json

from loglayer.builtin.json_field import JsonFieldLayer
from loglayer.json_logs import detect_json_lines, resolve_field


def _line(obj) -> str:
    return json.dumps(obj, ensure_ascii=False)


def test_resolve_literal_dotted_keys():
    assert resolve_field({"k8s.pod": "api-1"}, "k8s.pod") == (True, "api-1")
    assert resolve_field({"nested": {"a.b": 2}}, "nested.a.b") == (True, 2)
    assert resolve_field({"a.b": {"c": 1}}, "a.b.c") == (True, 1)
    assert resolve_field({"a": {"b": 1}}, "a.b") == (True, 1)

    # 同一路径同时存在字面键与嵌套结构时，字面键优先
    assert resolve_field({"a": {"b": 1}, "a.b": 2}, "a.b") == (True, 2)
    assert resolve_field({"a": {"b": 1}, "a.b": 2}, "a.b") != (True, 1)

    # 数组下标 + 字面键
    assert resolve_field({"items": [{"k8s.pod": "x"}]}, "items.0.k8s.pod") == (True, "x")
    assert resolve_field({"items": [{"k8s.pod": "x"}]}, "items.1.k8s.pod") == (False, None)

    assert resolve_field({}, "") == (False, None)
    assert resolve_field({"a": 1}, "a.b") == (False, None)


def test_detect_json_lines_collects_literal_dotted_keys():
    lines = [
        _line(
            {
                "k8s.pod": "api-1",
                "nested": {"a.b": 2},
                "level": "INFO",
                "": "skip",
            }
        )
        for _ in range(3)
    ]

    info = detect_json_lines(lines)

    assert info.is_json_lines is True
    assert "k8s.pod" in info.field_paths
    assert "nested.a.b" in info.field_paths
    assert "" not in info.field_paths
    assert info.field_values["k8s.pod"] == ["api-1"]
    assert info.field_values["nested.a.b"] == ["2"]


def test_json_field_filter_supports_literal_dotted_keys():
    line = _line({"k8s.pod": "api-1", "nested": {"a.b": 2}, "count": 5})

    def layer(field, operator="equals", value=""):
        return JsonFieldLayer({"field": field, "operator": operator, "value": value})

    assert layer("k8s.pod", "equals", "api-1").filter_line(line) is True
    assert layer("k8s.pod", "equals", "api-2").filter_line(line) is False
    assert layer("nested.a.b", "equals", "2").filter_line(line) is True
    assert layer("nested.a.b", "gt", "1").filter_line(line) is True
    assert layer("k8s.pod", "exists").filter_line(line) is True
    assert layer("missing.pod", "exists").filter_line(line) is False

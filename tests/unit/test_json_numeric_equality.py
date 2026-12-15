"""JSON 数值 equals 表示一致性验收测试。"""

import json

from loglayer.builtin.json_field import JsonFieldLayer


def _line(obj) -> str:
    return json.dumps(obj, ensure_ascii=False)


def _layer(field: str, value: str, operator: str = "equals") -> JsonFieldLayer:
    return JsonFieldLayer({"field": field, "operator": operator, "value": value})


def test_numeric_equals_accepts_equivalent_representations():
    line = _line({"int": 1, "float": 1.0, "big": 100000000000000000000})

    assert _layer("int", "1.0").filter_line(line) is True
    assert _layer("int", "1e0").filter_line(line) is True
    assert _layer("float", "1").filter_line(line) is True
    assert _layer("float", "1.0").filter_line(line) is True
    assert _layer("float", "1e0").filter_line(line) is True
    assert _layer("big", "100000000000000000000").filter_line(line) is True


def test_numeric_equals_rejects_non_numeric_and_different_values():
    line = _line({"v": 1.0})

    assert _layer("v", "1.5").filter_line(line) is False
    assert _layer("v", "abc").filter_line(line) is False
    assert _layer("v", "0x10").filter_line(line) is False
    assert _layer("missing", "1").filter_line(line) is False


def test_string_equals_keeps_string_semantics():
    line = _line({"v": "1.0", "s": "ERROR"})

    assert _layer("v", "1").filter_line(line) is False
    assert _layer("v", "1.0").filter_line(line) is True
    assert _layer("s", "error").filter_line(line) is False
    assert (
        JsonFieldLayer(
            {"field": "s", "operator": "equals", "value": "error", "ignoreCase": True}
        ).filter_line(line)
        is True
    )


def test_boolean_and_null_equals_unchanged():
    line = _line({"ok": True, "none": None})

    assert _layer("ok", "true").filter_line(line) is True
    assert _layer("ok", "1").filter_line(line) is False
    assert _layer("none", "null").filter_line(line) is True

"""JSON Lines 检测与字段路径提取测试（structured-json-logs）。"""

import json
import os
import sys

sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "backend"))

from loglayer.json_logs import (  # noqa: E402
    MAX_FIELD_DEPTH,
    MAX_FIELD_PATHS,
    MAX_FIELD_VALUES,
    MAX_FIELD_VALUE_LENGTH,
    detect_json_lines,
    parse_json_object,
)


def _line(obj) -> str:
    return json.dumps(obj, ensure_ascii=False)


def test_detects_json_lines_and_extracts_nested_paths():
    lines = [
        _line(
            {
                "level": "INFO",
                "message": "启动",
                "context": {"user": {"id": 42}},
                "items": [{"id": "a"}],
                "secret": "token-value",
            }
        )
        for _ in range(5)
    ] + ["plain text line"]

    info = detect_json_lines(lines)

    assert info.is_json_lines is True
    for path in ("level", "message", "context", "context.user", "context.user.id"):
        assert path in info.field_paths
    assert "items.0.id" in info.field_paths
    # field_paths 只包含路径；采样值单独放在 field_values
    assert "token-value" not in info.field_paths
    assert "42" not in info.field_paths
    assert info.field_values["secret"] == ["token-value"]
    assert info.field_values["context.user.id"] == ["42"]


def test_threshold_boundary_80_percent():
    json_lines = [_line({"level": "INFO"}) for _ in range(4)]
    assert detect_json_lines(json_lines + ["plain"]).is_json_lines is True
    assert detect_json_lines(json_lines[:3] + ["plain", "plain"]).is_json_lines is False
    assert detect_json_lines(json_lines[:3] + ["plain", "plain"]).field_paths == []


def test_rejects_non_object_and_invalid_json():
    lines = [
        "[1, 2, 3]",
        '"just a string"',
        "123",
        "{broken json",
        _line({"level": "INFO"}),
    ]

    info = detect_json_lines(lines)

    assert info.is_json_lines is False
    assert info.field_paths == []


def test_ignores_blank_lines_and_samples_first_200_non_empty():
    assert detect_json_lines([]).is_json_lines is False
    assert detect_json_lines(["", "  ", "\t"]).is_json_lines is False

    # 前 200 个非空行全是 JSON，后续文本行不参与采样
    json_lines = [_line({"level": "INFO"}) for _ in range(200)]
    info = detect_json_lines([""] * 10 + json_lines + ["plain"] * 100)
    assert info.is_json_lines is True

    # 前 200 个非空行全是文本，后续 JSON 行不参与采样
    info = detect_json_lines(["plain"] * 200 + json_lines)
    assert info.is_json_lines is False


def test_field_paths_limited_by_depth_and_count():
    deep = {"l1": {"l2": {"l3": {"l4": {"l5": {"l6": 1}}}}}}
    flat = {f"key{i}": i for i in range(MAX_FIELD_PATHS + 30)}

    info = detect_json_lines([_line({**deep, **flat})])

    assert info.is_json_lines is True
    assert len(info.field_paths) <= MAX_FIELD_PATHS
    assert len(info.field_paths) == len(set(info.field_paths))
    # 深度上限：超过 MAX_FIELD_DEPTH 段不再继续展开
    assert "l1.l2" in info.field_paths
    assert "l1.l2.l3.l4.l5" not in info.field_paths
    assert MAX_FIELD_DEPTH >= 2


def test_parse_json_object():
    assert parse_json_object('{"a": 1}') == {"a": 1}
    assert parse_json_object('  {"a": [1, 2]}  ') == {"a": [1, 2]}
    assert parse_json_object("[1, 2]") is None
    assert parse_json_object('"text"') is None
    assert parse_json_object("not json") is None
    assert parse_json_object("") is None


def test_field_values_top_n_and_scalar_formatting():
    lines = [
        _line(
            {
                "level": "INFO",
                "user": {"id": 1},
                "ok": True,
                "none": None,
                "tags": ["a", "b"],
                "nested": {"a": 1},
                "long": "x" * (MAX_FIELD_VALUE_LENGTH + 1),
                "empty": "",
            }
        )
        for _ in range(2)
    ] + [
        _line({"level": "ERROR", "user": {"id": 2}, "ok": False, "none": None})
        for _ in range(3)
    ]

    info = detect_json_lines(lines)

    assert info.is_json_lines is True
    assert info.field_values["level"][0] == "ERROR"
    assert set(info.field_values["level"]) == {"ERROR", "INFO"}
    assert set(info.field_values["ok"]) == {"true", "false"}
    assert info.field_values["none"] == ["null"]
    assert set(info.field_values["user.id"]) == {"1", "2"}
    # 对象/数组/空字符串/超长值不进入候选值
    assert "user" not in info.field_values
    assert "tags" not in info.field_values
    assert "nested" not in info.field_values
    assert "long" not in info.field_values
    assert "empty" not in info.field_values
    # 所有候选值键均属于字段路径
    assert set(info.field_values).issubset(set(info.field_paths))


def test_field_values_length_boundary_is_inclusive():
    exact = "a" * MAX_FIELD_VALUE_LENGTH
    info = detect_json_lines(
        [_line({"ok": exact}), _line({"ok": exact + "b"})]
    )
    assert info.field_values["ok"] == [exact]


def test_field_values_limited_to_top_n_with_deterministic_order():
    values = [f"v{i}" for i in range(MAX_FIELD_VALUES + 3)]
    lines = [_line({"level": value}) for value in values]
    lines.append(_line({"level": "v0"}))  # v0 频次最高，应排第一
    info = detect_json_lines(lines)

    top = info.field_values["level"]
    assert len(top) == MAX_FIELD_VALUES
    assert top[0] == "v0"
    assert top[1:] == sorted(top[1:])


def test_field_values_empty_for_non_json_lines():
    info = detect_json_lines(["plain", "still plain", "also plain"])
    assert info.is_json_lines is False
    assert info.field_values == {}
    assert detect_json_lines([]).field_values == {}

"""JSON Lines 检测、字段路径提取与逐行解析工具。"""

from __future__ import annotations

import json
import math
from collections import Counter
from dataclasses import dataclass, field
from typing import Any, Iterable

MAX_SAMPLE_LINES = 200
JSON_LINES_RATIO = 0.8
MAX_FIELD_PATHS = 40
MAX_FIELD_DEPTH = 4
MAX_FIELD_VALUES = 5
MAX_FIELD_VALUE_LENGTH = 80


@dataclass(frozen=True)
class JsonLinesInfo:
    is_json_lines: bool
    field_paths: list[str]
    field_values: dict[str, list[str]] = field(default_factory=dict)


def parse_json_object(content: str) -> dict[str, Any] | None:
    """把一行文本解析为顶层 JSON 对象；数组/标量/非法 JSON 返回 None。"""
    stripped = content.strip()
    if not stripped.startswith("{"):
        return None
    try:
        value = json.loads(stripped)
    except (ValueError, TypeError):
        return None
    return value if isinstance(value, dict) else None


def resolve_field(data: Any, path: str) -> tuple[bool, Any]:
    """按点路径读取字段（支持嵌套 dict、数组下标与含点号的字面键）。

    每一层优先匹配“剩余路径的最长字面前缀”作为键，例如
    ``{"nested": {"a.b": 2}}`` 的 ``nested.a.b`` 会先命中 ``nested``，
    再在子对象中命中字面键 ``a.b``。若同一层同时存在嵌套结构与字面键，
    字面键优先；数组下标仍按数字段访问。
    """
    if not path:
        return False, None
    segments = path.split(".")
    current = data
    index = 0
    while index < len(segments):
        if isinstance(current, dict):
            matched_key: str | None = None
            matched_end = index
            for end in range(len(segments), index, -1):
                key = ".".join(segments[index:end])
                if key in current:
                    matched_key = key
                    matched_end = end
                    break
            if matched_key is None:
                return False, None
            current = current[matched_key]
            index = matched_end
        elif isinstance(current, list):
            segment = segments[index]
            if not segment.isdigit():
                return False, None
            item_index = int(segment)
            if item_index >= len(current):
                return False, None
            current = current[item_index]
            index += 1
        else:
            return False, None
    return True, current


def _collect_field_paths(
    value: Any,
    prefix: str,
    depth: int,
    paths: list[str],
    seen: set[str],
) -> None:
    if len(paths) >= MAX_FIELD_PATHS:
        return
    if isinstance(value, dict):
        for key, child in value.items():
            if len(paths) >= MAX_FIELD_PATHS:
                return
            key_text = str(key)
            if not key_text:
                continue
            path = f"{prefix}.{key_text}" if prefix else key_text
            if path not in seen:
                seen.add(path)
                paths.append(path)
            if depth < MAX_FIELD_DEPTH:
                _collect_field_paths(child, path, depth + 1, paths, seen)
    elif isinstance(value, list) and value and depth <= MAX_FIELD_DEPTH:
        index_path = f"{prefix}.0" if prefix else "0"
        _collect_field_paths(value[0], index_path, depth + 1, paths, seen)


def _format_field_value(value: Any) -> str | None:
    """把标量字段值格式化为候选值文本；空串/超长串/非标量返回 None。"""
    if value is None:
        return "null"
    if isinstance(value, bool):
        return "true" if value else "false"
    if isinstance(value, (int, float)):
        if isinstance(value, float) and not math.isfinite(value):
            return None
        return str(value)
    if isinstance(value, str):
        if not value or len(value) > MAX_FIELD_VALUE_LENGTH:
            return None
        return value
    return None


def _collect_field_values(
    objects: list[dict[str, Any]], paths: list[str]
) -> dict[str, list[str]]:
    """从已采样对象与字段路径中收集每个字段的高频标量值（最多 MAX_FIELD_VALUES 个）。"""
    result: dict[str, list[str]] = {}
    for path in paths:
        counts: Counter[str] = Counter()
        for obj in objects:
            found, value = resolve_field(obj, path)
            if not found:
                continue
            formatted = _format_field_value(value)
            if formatted is not None:
                counts[formatted] += 1
        if counts:
            top = sorted(counts.items(), key=lambda item: (-item[1], item[0]))
            result[path] = [value for value, _ in top[:MAX_FIELD_VALUES]]
    return result


def detect_json_lines(
    lines: Iterable[str], *, max_lines: int = MAX_SAMPLE_LINES
) -> JsonLinesInfo:
    """采样前 max_lines 个非空行：≥80% 为 JSON 对象则判定为 JSON Lines。"""
    sampled: list[str] = []
    for line in lines:
        if not line.strip():
            continue
        sampled.append(line)
        if len(sampled) >= max_lines:
            break
    if not sampled:
        return JsonLinesInfo(False, [])

    objects: list[dict[str, Any]] = []
    for line in sampled:
        parsed = parse_json_object(line)
        if parsed is not None:
            objects.append(parsed)
    if len(objects) / len(sampled) < JSON_LINES_RATIO:
        return JsonLinesInfo(False, [])

    paths: list[str] = []
    seen: set[str] = set()
    for obj in objects:
        _collect_field_paths(obj, "", 1, paths, seen)
        if len(paths) >= MAX_FIELD_PATHS:
            break
    return JsonLinesInfo(True, paths, _collect_field_values(objects, paths))

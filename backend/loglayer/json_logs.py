"""JSON Lines 检测、字段路径提取与逐行解析工具。"""

from __future__ import annotations

import json
from dataclasses import dataclass
from typing import Any, Iterable

MAX_SAMPLE_LINES = 200
JSON_LINES_RATIO = 0.8
MAX_FIELD_PATHS = 40
MAX_FIELD_DEPTH = 4


@dataclass(frozen=True)
class JsonLinesInfo:
    is_json_lines: bool
    field_paths: list[str]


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
    """按点路径读取字段（支持嵌套 dict 与数组下标），返回 (是否存在, 值)。"""
    if not path:
        return False, None
    current = data
    for segment in path.split("."):
        if segment == "":
            return False, None
        if isinstance(current, dict):
            if segment not in current:
                return False, None
            current = current[segment]
        elif isinstance(current, list):
            if not segment.isdigit():
                return False, None
            index = int(segment)
            if index >= len(current):
                return False, None
            current = current[index]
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
            path = f"{prefix}.{key_text}" if prefix else key_text
            if path not in seen:
                seen.add(path)
                paths.append(path)
            if depth < MAX_FIELD_DEPTH:
                _collect_field_paths(child, path, depth + 1, paths, seen)
    elif isinstance(value, list) and value and depth <= MAX_FIELD_DEPTH:
        index_path = f"{prefix}.0" if prefix else "0"
        _collect_field_paths(value[0], index_path, depth + 1, paths, seen)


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
    return JsonLinesInfo(True, paths)

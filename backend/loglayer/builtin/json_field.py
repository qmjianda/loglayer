"""JSON 字段过滤图层：按 JSON 字段路径与值筛选日志行。"""

from __future__ import annotations

import re

from loglayer.core import FilterLayer
from loglayer.json_logs import parse_json_object, resolve_field
from loglayer.ui import BoolInput, DropdownInput, StrInput

OPERATOR_OPTIONS = [
    {"label": "等于", "value": "equals"},
    {"label": "包含", "value": "contains"},
    {"label": "正则", "value": "regex"},
    {"label": "存在", "value": "exists"},
    {"label": "大于", "value": "gt"},
    {"label": "小于", "value": "lt"},
]
_VALID_OPERATORS = {option["value"] for option in OPERATOR_OPTIONS}


class JsonFieldLayer(FilterLayer):
    """按 JSON 字段路径过滤：非 JSON 行、缺失字段与类型不符均不匹配。"""

    display_name = "JSON Lines 字段过滤"
    description = "按 JSON 字段路径与值过滤 JSON Lines 行（仅支持每行一个完整 JSON 对象，不支持多行格式化 JSON）"
    icon = "json"

    inputs = [
        StrInput(
            "field",
            "字段路径",
            value="",
            info="点路径，如 context.user.id、items.0.id 或字面键 k8s.pod",
        ),
        DropdownInput("operator", "运算符", options=OPERATOR_OPTIONS, value="equals"),
        StrInput("value", "匹配值", value="", info="gt/lt 按数值解析"),
        BoolInput("ignoreCase", "忽略大小写", value=False),
    ]

    def __init__(self, config=None):
        super().__init__(config)
        raw_field = self.config.get("field", self.field)
        self.field = "" if raw_field is None else str(raw_field).strip()
        raw_operator = self.config.get("operator", self.operator)
        self.operator = str(raw_operator or "equals")
        raw_value = self.config.get("value", self.value)
        self.value = "" if raw_value is None else str(raw_value)
        self.ignore_case = bool(self.config.get("ignoreCase", self.ignoreCase))
        self._regex: re.Pattern[str] | None = None
        self._number: float | None = None
        self._active = self._validate_config()

    def _validate_config(self) -> bool:
        if not self.field or self.operator not in _VALID_OPERATORS:
            return False
        if self.operator == "exists":
            return True
        if self.value == "":
            return False
        if self.operator == "regex":
            try:
                self._regex = re.compile(self.value)
            except re.error:
                return False
            return True
        if self.operator in ("gt", "lt"):
            try:
                self._number = float(self.value)
            except ValueError:
                return False
            return True
        return True

    def filter_line(self, content: str, index: int = -1) -> bool:
        if not self._active:
            return True
        obj = parse_json_object(content)
        if obj is None:
            return False
        found, value = resolve_field(obj, self.field)
        if self.operator == "exists":
            return found
        if not found:
            return False
        if self.operator == "equals":
            return self._equals(value)
        if self.operator == "contains":
            return self._contains(value)
        if self.operator == "regex":
            return (
                isinstance(value, str)
                and self._regex is not None
                and self._regex.search(value) is not None
            )
        if self.operator in ("gt", "lt"):
            if isinstance(value, bool) or not isinstance(value, (int, float)):
                return False
            if self._number is None:
                return False
            return value > self._number if self.operator == "gt" else value < self._number
        return False

    def _equals(self, value) -> bool:
        if isinstance(value, str):
            if self.ignore_case:
                return value.casefold() == self.value.casefold()
            return value == self.value
        if isinstance(value, bool):
            return ("true" if value else "false") == self.value.lower()
        if value is None:
            return self.value.lower() == "null"
        if isinstance(value, (int, float)):
            # Python str(1.0) == "1.0"，而前端 JSON.parse 后是 1；
            # 按数值比较，保证 1/1.0/1e0 在过滤与高亮中语义一致。
            try:
                return float(value) == float(self.value)
            except (TypeError, ValueError, OverflowError):
                return False
        return False

    def _contains(self, value) -> bool:
        if not isinstance(value, str):
            return False
        if self.ignore_case:
            return self.value.casefold() in value.casefold()
        return self.value in value

"""JSON 字段高亮图层：按 JSON 字段条件给整行着色。"""

from loglayer.builtin.json_field import OPERATOR_OPTIONS
from loglayer.core import RenderingLayer
from loglayer.ui import BoolInput, ColorInput, DropdownInput, RangeInput, StrInput


class JsonFieldHighlightLayer(RenderingLayer):
    """按嵌套字段/数值阈值等条件下给可见行添加背景色，保留上下文。"""

    display_name = "JSON Lines 字段高亮"
    description = "按 JSON 字段条件给 JSON Lines 行着色（如 status=500 或 duration_ms>1000；仅支持每行一个完整 JSON 对象，不支持多行格式化 JSON）"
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
        ColorInput("color", "行背景色", value="#ef4444"),
        RangeInput("opacity", "不透明度", value=20, min=5, max=50),
    ]

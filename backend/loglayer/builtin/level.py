
import re

from loglayer.rg_command import pattern_args
from loglayer.ui import MultiSelectInput
from loglayer.core import NativeFilterLayer

LEVEL_OPTIONS = ["INFO", "WARN", "ERROR", "DEBUG", "TRACE", "FATAL"]


class LevelLayer(NativeFilterLayer):
    """等级图层：按日志等级进行过滤"""
    display_name = "等级图层"
    description = "按日志等级进行过滤"
    icon = "level"
    
    inputs = [
        MultiSelectInput("levels", "选择等级", options=LEVEL_OPTIONS, value=list(LEVEL_OPTIONS))
    ]

    def _level_pattern(self) -> str:
        """转义等级名并加词边界，避免 INFO 命中 INFORMATION 等子串。"""
        return r"\b(?:" + "|".join(map(re.escape, self.levels)) + r")\b"

    def __init__(self, config=None):
        super().__init__(config)
        self._python_pattern = (
            re.compile(self._level_pattern(), re.IGNORECASE) if self.levels else None
        )

    def supports_python_filter(self) -> bool:
        return True

    def get_rg_args(self) -> list:
        if not self.levels:
            # Hide all if none selected
            return pattern_args(".*", regex=True, case_sensitive=True, invert=True)
        return pattern_args(self._level_pattern(), regex=True, case_sensitive=False)

    def filter_line(self, content: str, index: int = -1) -> bool:
        """与 rg 整词/大小写不敏感语义一致的 Python 判定。"""
        if self._python_pattern is None:
            return False
        return self._python_pattern.search(content) is not None

    def stats_query(self) -> dict | None:
        if not self.levels:
            return None
        # 统计必须与过滤使用相同的整词/大小写语义，否则计数与可见行不一致。
        return {
            "query": self._level_pattern(),
            "regex": True,
            "caseSensitive": False,
        }

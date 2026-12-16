
import re

from loglayer.rg_command import pattern_args
from loglayer.ui import SearchInput, BoolInput
from loglayer.core import NativeFilterLayer

class FilterLayer(NativeFilterLayer):
    """过滤图层：使用 ripgrep 进行高效文本过滤"""
    display_name = "过滤图层"
    description = "使用 ripgrep 进行高效文本过滤"
    icon = "filter"
    
    inputs = [
        SearchInput("query", "搜索模式", info="支持正则表达式"),
        BoolInput("invert", "排除模式", value=False)
    ]

    def __init__(self, config=None):
        super().__init__(config)
        self._python_pattern: re.Pattern[str] | None = None
        self._python_invalid = False
        raw = getattr(self, "query", "")
        if not raw:
            return
        text = str(raw)
        pattern = text if getattr(self, "regex", False) else re.escape(text)
        if getattr(self, "wholeWord", False):
            pattern = rf"(?<!\w)(?:{pattern})(?!\w)"
        flags = 0 if getattr(self, "caseSensitive", False) else re.IGNORECASE
        try:
            self._python_pattern = re.compile(pattern, flags)
        except re.error:
            self._python_invalid = True

    def supports_python_filter(self) -> bool:
        return True

    def get_rg_args(self) -> list:
        if not self.query:
            return []
        return pattern_args(
            self.query,
            regex=self.regex,
            case_sensitive=self.caseSensitive,
            whole_word=self.wholeWord,
            invert=self.invert,
        )

    def filter_line(self, content: str, index: int = -1) -> bool:
        """与 get_rg_args 开关一致的 Python 判定（有序回退路径使用）。"""
        if not getattr(self, "query", ""):
            return True
        if self._python_invalid or self._python_pattern is None:
            raise ValueError(f"invalid filter regex: {getattr(self, 'query', '')}")
        matched = self._python_pattern.search(content) is not None
        return not matched if bool(getattr(self, "invert", False)) else matched

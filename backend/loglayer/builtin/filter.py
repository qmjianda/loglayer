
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

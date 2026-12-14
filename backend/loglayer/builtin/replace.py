import re
from loglayer.ui import SearchInput, StrInput
from loglayer.core import TransformLayer


class ReplaceLayer(TransformLayer):
    """替换图层：按搜索开关替换内容（支持 $1 等捕获组引用）"""
    display_name = "替换图层"
    description = "使用正则表达式替换内容"
    icon = "transform"
    
    inputs = [
        SearchInput("find", "查找内容", info="支持正则表达式"),
        StrInput("replace", "替换为", info="支持 $1, $2 引用")
    ]

    def __init__(self, config=None):
        super().__init__(config)
        self._pattern: re.Pattern[str] | None = None
        self._replacement = self._convert_replacement(str(self.replace or ""))
        self._compile()

    def _compile(self) -> None:
        if not self.find:
            return
        raw = str(self.find)
        pattern = raw if getattr(self, "find_regex", False) else re.escape(raw)
        if getattr(self, "find_wholeWord", False):
            pattern = rf"(?<!\w)(?:{pattern})(?!\w)"
        flags = 0 if getattr(self, "find_caseSensitive", False) else re.IGNORECASE
        try:
            self._pattern = re.compile(pattern, flags)
        except re.error:
            self._pattern = None

    @staticmethod
    def _convert_replacement(template: str) -> str:
        """把 $1/${1}/$0/$$ 引用转换为 Python re.sub 语法，保留 \\1/\\g<1> 写法。"""
        out: list[str] = []
        i = 0
        while i < len(template):
            ch = template[i]
            if ch != "$":
                out.append(ch)
                i += 1
                continue
            nxt = template[i + 1] if i + 1 < len(template) else ""
            if nxt == "$":
                out.append("$")
                i += 2
            elif nxt == "{":
                end = template.find("}", i + 2)
                digits = template[i + 2:end] if end != -1 else ""
                if digits.isdigit():
                    out.append(f"\\g<{digits}>")
                    i = end + 1
                else:
                    out.append("$")
                    i += 1
            elif nxt.isdigit():
                j = i + 1
                while j < len(template) and template[j].isdigit():
                    j += 1
                out.append(f"\\g<{template[i + 1:j]}>")
                i = j
            else:
                out.append("$")
                i += 1
        return "".join(out)

    def process_line(self, content: str) -> str:
        if self._pattern is None:
            return content
        try:
            return self._pattern.sub(self._replacement, content)
        except (re.error, IndexError):
            return content

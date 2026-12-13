
import re

from loglayer.rg_command import pattern_args
from loglayer.ui import MultiSelectInput
from loglayer.core import NativeFilterLayer

class LevelLayer(NativeFilterLayer):
    """等级图层：按日志等级进行过滤"""
    display_name = "等级图层"
    description = "按日志等级进行过滤"
    icon = "level"
    
    inputs = [
        MultiSelectInput("levels", "选择等级", options=["INFO", "WARN", "ERROR", "DEBUG", "FATAL"], value=["INFO", "WARN", "ERROR", "DEBUG", "FATAL"])
    ]

    def get_rg_args(self) -> list:
        if not self.levels:
            # Hide all if none selected
            return pattern_args(".*", regex=True, case_sensitive=True, invert=True)
        # Combine levels into an OR regex
        pattern = "|".join(self.levels)
        return pattern_args(pattern, regex=True, case_sensitive=False)

    def stats_query(self) -> dict | None:
        if not self.levels:
            return None
        return {
            "query": f"\\b({'|'.join(map(re.escape, self.levels))})\\b",
            "regex": True,
            "caseSensitive": True,
        }

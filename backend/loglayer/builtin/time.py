"""时间范围图层：按时间戳筛选日志。"""

import array
import os
import re

from loglayer.core import FilterLayer, PrefilterResult
from loglayer.time_index import TimeRangeIndex, match_timestamp_text
from loglayer.time_parse import TimeRangeMatcher
from loglayer.ui import StrInput


class TimeLayer(FilterLayer):
    """时间范围图层：按时间戳筛选日志"""

    display_name = "自定义时间范围"
    description = "按自定义时间正则与格式筛选日志（起止留空不限）"
    icon = "time"

    inputs = [
        StrInput("pattern", "时间正则", value=r"^(\d{4}-\d{2}-\d{2}\s+\d{2}:\d{2}:\d{2})", info="需包含一个捕获组；无捕获组时使用整个匹配"),
        StrInput("format", "时间格式", value="%Y-%m-%d %H:%M:%S", info="Python strptime 格式"),
        StrInput("start", "开始时间", value="", info="留空表示不限"),
        StrInput("end", "结束时间", value="", info="留空表示不限"),
    ]

    def __init__(self, config=None):
        super().__init__(config)
        self.pattern_re = None
        self.matcher: TimeRangeMatcher | None = None
        self.start_dt = None
        self.end_dt = None

        try:
            if self.pattern:
                self.pattern_re = re.compile(self.pattern)
            self.matcher = TimeRangeMatcher(self.format, self.start, self.end)
            if self.matcher.has_bounds:
                self.start_dt = self.matcher.start_dt
                self.end_dt = self.matcher.end_dt
        except Exception:
            self.matcher = None

    def filter_line(self, content: str, index: int = -1) -> bool:
        if not self.pattern_re or self.matcher is None or not self.matcher.has_bounds:
            return True

        match = self.pattern_re.search(content)
        if not match:
            return False
        return self.matcher.strict_contains(match_timestamp_text(match))

    def build_prefilter(self, reader, *, cancel=None, progress=None, cache=None):
        if os.environ.get("LOGLAYER_DISABLE_TIME_INDEX") == "1":
            return None
        if reader is None or not self.pattern_re or self.matcher is None:
            return None
        if not self.matcher.has_bounds:
            return None
        if self.matcher.invalid:
            return PrefilterResult(array.array("I"))

        key = (self.pattern, self.format)
        index = cache.get(key) if cache is not None else None
        reader_total = int(getattr(reader, "line_count", 0))
        if index is not None and index.total_lines < reader_total:
            # live-tail 追加：只索引新增行；失败/取消时回退全量重建
            if not index.extend(
                reader,
                self.pattern_re,
                self.matcher,
                cancel=cancel,
                progress=progress,
            ):
                index = None
        if index is None or index.total_lines != reader_total:
            index = TimeRangeIndex.build(
                reader,
                self.pattern_re,
                self.matcher,
                cancel=cancel,
                progress=progress,
            )
            if index is None:
                return None
            if cache is not None:
                if len(cache) >= 4 and key not in cache:
                    cache.clear()
                cache[key] = index

        indices = index.query(
            reader,
            self.pattern_re,
            self.matcher,
            cancel=cancel,
            progress=progress,
        )
        if indices is None:
            return None
        return PrefilterResult(indices)

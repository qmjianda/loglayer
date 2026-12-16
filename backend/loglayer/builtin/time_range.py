"""
Time Range Filter Layer - 时间范围过滤层
支持按时间范围过滤日志，自动检测常见时间戳格式
"""
import math
import re
from datetime import datetime, timedelta, timezone
from typing import Optional, Tuple, List
from loglayer.ui import StrInput, DropdownInput, BoolInput
from loglayer.core import FilterLayer, LayerStage
from loglayer.time_parse import parse_datetime


# 常见时间戳格式
TIMESTAMP_PATTERNS = [
    # ISO 8601: 2024-01-15T10:30:45.123Z / +08:00
    (r'(\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(?:[.,]\d+)?(?:Z|[+-]\d{2}:?\d{2})?)', '%Y-%m-%dT%H:%M:%S'),
    # Standard: 2024-01-15 10:30:45.123 / ,123
    (r'(\d{4}-\d{2}-\d{2}\s+\d{2}:\d{2}:\d{2}(?:[.,]\d+)?)', '%Y-%m-%d %H:%M:%S'),
    # US format: 01/15/2024 10:30:45
    (r'(\d{2}/\d{2}/\d{4}\s+\d{2}:\d{2}:\d{2})', '%m/%d/%Y %H:%M:%S'),
    # Log4j: 2024-01-15 10:30:45,123
    (r'(\d{4}-\d{2}-\d{2}\s+\d{2}:\d{2}:\d{2},\d{3})', '%Y-%m-%d %H:%M:%S,%f'),
    # Simple: 10:30:45
    (r'(\d{2}:\d{2}:\d{2})', '%H:%M:%S'),
    # Unix timestamp: 10 位秒或 13 位毫秒
    (r'(?<!\d)(\d{13}|\d{10})(?!\d)', 'unix'),
]

_TZ_SUFFIX = re.compile(r"(?:Z|[+-]\d{2}:?\d{2})$", re.IGNORECASE)


def _normalize_datetime(value: datetime) -> datetime:
    """把 aware 时间归一到 UTC naive，保证可与无时区日志行/边界比较。"""
    if value.tzinfo is not None:
        return value.astimezone(timezone.utc).replace(tzinfo=None)
    return value


def _parse_timestamp(text: str, fmt: str) -> datetime:
    """按基础格式及毫秒/时区变体解析时间戳，统一返回 UTC naive。

    内置 ISO 正则允许 ``Z``/偏移与毫秒，但基础 fmt 不含 ``%z``/``%f``；
    这里生成候选格式，避免带时区的常见日志被当作 1900 年或直接丢弃。
    """
    candidates = [fmt]
    if "%f" not in fmt and "%S" in fmt:
        if "." in text:
            candidates.append(fmt.replace("%S", "%S.%f"))
        if "," in text:
            candidates.append(fmt.replace("%S", "%S,%f"))
    if "%z" not in fmt and _TZ_SUFFIX.search(text):
        candidates.extend([candidate + "%z" for candidate in list(candidates)])

    last_error: Exception | None = None
    for candidate in candidates:
        try:
            return _normalize_datetime(parse_datetime(text, candidate))
        except (ValueError, TypeError, OSError) as error:
            last_error = error
    raise ValueError(f"cannot parse timestamp {text!r} with {fmt!r}") from last_error



class TimeRangeFilterLayer(FilterLayer):
    """
    时间范围过滤层
    根据时间戳过滤日志行
    """
    display_name = "时间范围过滤"
    description = "按时间范围过滤日志"
    icon = "clock"
    stage = LayerStage.LOGIC
    
    inputs = [
        StrInput("start_time", "开始时间 (ISO 格式)", value="", info="留空表示不限"),
        StrInput("end_time", "结束时间 (ISO 格式)", value="", info="留空表示不限"),
        DropdownInput("time_format", "时间格式", options=[
            {"value": "auto", "label": "自动检测"},
            {"value": "iso", "label": "ISO 8601"},
            {"value": "standard", "label": "标准格式"},
            {"value": "unix", "label": "Unix 时间戳"},
        ], value="auto"),
        BoolInput("exclude_outside_range", "排除范围外的日志", value=True),
    ]
    
    def __init__(self, config=None):
        super().__init__(config)
        # 注意：start_time/end_time 是 Component 从配置绑定的原始值，
        # 不能用 None 覆盖，否则配置会被吞掉。解析结果放内部边界字段。
        self._start_bound: Optional[datetime] = None
        self._end_bound: Optional[datetime] = None
        self._compiled_patterns: List[Tuple[re.Pattern, str]] = []

        self._parse_time_config()
        self._compile_patterns()

    def _parse_time_config(self):
        """解析时间配置"""
        try:
            self._start_bound = self._parse_datetime(
                getattr(self, "start_time", None)
            )
        except Exception as e:
            print(f"[TimeRangeFilter] Invalid start_time: {e}")
            self._start_bound = None

        try:
            self._end_bound = self._parse_datetime(getattr(self, "end_time", None))
        except Exception as e:
            print(f"[TimeRangeFilter] Invalid end_time: {e}")
            self._end_bound = None
    
    def _parse_datetime(self, dt_str) -> Optional[datetime]:
        """解析日期时间字符串"""
        if not dt_str:
            return None
        if isinstance(dt_str, datetime):
            return _normalize_datetime(dt_str)

        # 尝试常见格式（含毫秒与时区后缀）
        formats = [
            '%Y-%m-%dT%H:%M:%S',
            '%Y-%m-%dT%H:%M:%S.%f',
            '%Y-%m-%dT%H:%M:%S%z',
            '%Y-%m-%dT%H:%M:%S.%f%z',
            '%Y-%m-%d %H:%M:%S',
            '%Y-%m-%d %H:%M:%S.%f',
            '%Y-%m-%d %H:%M:%S,%f',
            '%Y-%m-%d %H:%M:%S%z',
            '%Y-%m-%d %H:%M:%S.%f%z',
            '%Y-%m-%d %H:%M:%S,%f%z',
            '%Y-%m-%d',
            '%m/%d/%Y %H:%M:%S',
            '%m/%d/%Y',
        ]

        for fmt in formats:
            try:
                return _normalize_datetime(parse_datetime(dt_str, fmt))
            except (ValueError, TypeError):
                continue

        # 尝试 Unix 时间戳
        try:
            return _normalize_datetime(parse_datetime(dt_str, "unix"))
        except (ValueError, TypeError, OSError):
            pass

        return None
    
    # time_format 取值 → 对应的内置时间戳模式
    _FORMAT_PATTERNS = {
        "iso": (TIMESTAMP_PATTERNS[0],),
        "standard": (TIMESTAMP_PATTERNS[1], TIMESTAMP_PATTERNS[3]),
        "unix": (TIMESTAMP_PATTERNS[5],),
    }

    def _compile_patterns(self):
        """按 time_format 编译时间戳匹配正则；auto/未知值使用全部内置格式"""
        raw_format = getattr(self, "time_format", "auto")
        selected = TIMESTAMP_PATTERNS
        if raw_format and raw_format != "auto":
            selected = self._FORMAT_PATTERNS.get(str(raw_format), TIMESTAMP_PATTERNS)
        self._compiled_patterns = []
        for pattern, fmt in selected:
            try:
                self._compiled_patterns.append((re.compile(pattern), fmt))
            except re.error:
                pass
    
    def _extract_timestamp(self, line: str) -> Optional[datetime]:
        """从日志行中提取时间戳"""
        for pattern, fmt in self._compiled_patterns:
            match = pattern.search(line)
            if not match:
                continue
            ts_str = match.group(1)

            try:
                return _parse_timestamp(ts_str, fmt)
            except (ValueError, TypeError, OSError):
                continue

        return None

    def filter_line(self, content: str, index: int = -1) -> bool:
        """
        过滤日志行

        Returns:
            True: 保留该行
            False: 过滤掉该行
        """
        # 如果没有设置时间范围，保留所有行
        if not self._start_bound and not self._end_bound:
            return True

        # 提取时间戳
        timestamp = self._extract_timestamp(content)

        # 如果没有找到时间戳
        if timestamp is None:
            # 如果设置为排除范围外的日志，则过滤掉
            return not getattr(self, 'exclude_outside_range', True)

        # 检查时间范围
        if self._start_bound and timestamp < self._start_bound:
            return False

        if self._end_bound and timestamp > self._end_bound:
            return False

        return True

    def reset(self):
        """重置图层状态"""
        pass

    def get_time_range(self) -> Tuple[Optional[datetime], Optional[datetime]]:
        """获取当前时间范围"""
        return self._start_bound, self._end_bound

    def set_time_range(self, start: Optional[str], end: Optional[str]):
        """设置时间范围"""
        self.start_time = start
        self.end_time = end
        self._start_bound = self._parse_datetime(start) if start else None
        self._end_bound = self._parse_datetime(end) if end else None


class RelativeTimeFilterLayer(FilterLayer):
    """
    相对时间过滤层
    过滤最近 N 小时/分钟/天的日志
    """
    display_name = "相对时间过滤"
    description = "过滤最近 N 小时/分钟/天的日志"
    icon = "history"
    stage = LayerStage.LOGIC
    
    inputs = [
        DropdownInput("unit", "时间单位", options=[
            {"value": "minutes", "label": "分钟"},
            {"value": "hours", "label": "小时"},
            {"value": "days", "label": "天"},
        ], value="hours"),
        StrInput("value", "数值", value="1"),
        DropdownInput("anchor", "时间基准", options=[
            {"value": "now", "label": "当前时间"},
            {"value": "latest", "label": "最新日志时间"},
        ], value="now", info="历史归档日志建议选择最新日志时间"),
        BoolInput("exclude_older", "排除更早的日志", value=True),
    ]

    _LATEST_CACHE_KEY = "__relative_latest__"
    
    def __init__(self, config=None):
        super().__init__(config)
        self.cutoff_time: Optional[datetime] = None
        self._active = False
        self._delta: Optional[timedelta] = None
        self._anchor_mode: Optional[str] = None
        self.requires_full_recompute_on_append = False
        self._compiled_patterns: List[Tuple[re.Pattern, str]] = []
        self._compile_patterns()
        self._calculate_cutoff()

    def _compile_patterns(self):
        self._compiled_patterns = []
        for pattern, fmt in TIMESTAMP_PATTERNS:
            try:
                self._compiled_patterns.append((re.compile(pattern), fmt))
            except re.error:
                pass
    
    def _calculate_cutoff(self):
        """计算截止时间；非法配置保持 no-op，不静默回退为 1 小时。"""
        self.cutoff_time = None
        self._active = False
        self._delta = None
        self._anchor_mode = None
        self.requires_full_recompute_on_append = False
        raw_anchor = getattr(self, "anchor", "now")
        anchor = "now" if raw_anchor is None else raw_anchor
        if anchor not in ("now", "latest"):
            return
        raw_value = getattr(self, "value", 1)
        unit = getattr(self, "unit", "hours")
        if isinstance(raw_value, bool):
            return
        try:
            value = float(raw_value)
        except (TypeError, ValueError):
            return
        if not math.isfinite(value) or value <= 0:
            return
        if unit not in ("minutes", "hours", "days"):
            return
        try:
            if unit == "minutes":
                delta = timedelta(minutes=value)
            elif unit == "hours":
                delta = timedelta(hours=value)
            else:
                delta = timedelta(days=value)
        except OverflowError:
            return
        self._delta = delta
        self._anchor_mode = anchor
        if anchor == "now":
            self.cutoff_time = datetime.now() - delta
            self._active = True
        else:
            # latest 等待 prepare_reader 基于文件最大时间戳计算 cutoff；
            # watch 纯尾部追加会改变最新时间戳，需全量重算而非增量拼接。
            self.requires_full_recompute_on_append = bool(
                getattr(self, "exclude_older", True)
            )

    def _latest_timestamp(self, reader, cache=None) -> Optional[datetime]:
        """扫描文件最大时间戳；可复用/增量扩展 session time_index_cache。"""
        total = int(getattr(reader, "line_count", 0) or 0)
        if total <= 0:
            return None
        cached_total = 0
        latest: Optional[datetime] = None
        if isinstance(cache, dict):
            entry = cache.get(self._LATEST_CACHE_KEY)
            if isinstance(entry, tuple) and len(entry) == 2:
                old_total, old_latest = entry
                if (
                    isinstance(old_total, int)
                    and 0 <= old_total <= total
                ):
                    cached_total = old_total
                    latest = old_latest if isinstance(old_latest, datetime) else None
        for index in range(cached_total, total):
            try:
                line = reader.read_line(index)
            except Exception:
                continue
            timestamp = self._extract_timestamp(line)
            if timestamp is not None and (latest is None or timestamp > latest):
                latest = timestamp
        if isinstance(cache, dict):
            cache[self._LATEST_CACHE_KEY] = (total, latest)
        return latest

    def prepare_reader(self, reader, cache=None):
        """按文件快照准备 latest 锚点 cutoff；非 latest/非法配置保持现状。"""
        if self._anchor_mode != "latest" or self._delta is None:
            return
        if not bool(getattr(self, "exclude_older", True)):
            return
        if reader is None:
            self.cutoff_time = None
            self._active = False
            return
        latest = self._latest_timestamp(reader, cache=cache)
        if latest is None:
            self.cutoff_time = None
            self._active = False
            return
        self.cutoff_time = latest - self._delta
        self._active = True
    
    def _extract_timestamp(self, line: str) -> Optional[datetime]:
        """从日志行中提取时间戳（复用 TimeRangeFilterLayer 的逻辑）"""
        for pattern, fmt in self._compiled_patterns:
            match = pattern.search(line)
            if not match:
                continue
            ts_str = match.group(1)
            try:
                return _parse_timestamp(ts_str, fmt)
            except (ValueError, TypeError, OSError):
                continue

        return None
    
    def filter_line(self, content: str, index: int = -1) -> bool:
        """过滤日志行；非法配置/未激活时不过滤。"""
        if not self._active or not self.cutoff_time:
            return True
        
        timestamp = self._extract_timestamp(content)
        
        exclude_older = bool(getattr(self, "exclude_older", True))
        if timestamp is None:
            return not exclude_older
        if not exclude_older:
            return True
        # 检查是否在时间范围内（最近 N 时间单位）
        return timestamp >= self.cutoff_time
    
    def reset(self):
        """重置图层状态"""
        self._calculate_cutoff()

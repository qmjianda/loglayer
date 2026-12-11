"""bridge 包：文件会话、索引、管线与搜索实现。

对外导入路径：`from loglayer.bridge import FileBridge, LogSession, ...`。
"""

from .utils import (
    TIMING_ENABLED,
    timing,
    timing_start,
    resolve_file_path,
    get_creationflags,
    get_log_files_recursive,
    get_directory_contents,
)
from .cache import LRUCache
from .signal import Signal
from .search_matching import compute_search_matches
from .workers import (
    CustomThread,
    IndexingWorker,
    PipelineWorker,
    StatsWorker,
    PROCESS_CLEANUP_TIMEOUT,
)
from .session import LogSession
from .file_bridge import FileBridge

__all__ = [
    "TIMING_ENABLED",
    "timing",
    "timing_start",
    "resolve_file_path",
    "get_creationflags",
    "get_log_files_recursive",
    "get_directory_contents",
    "LRUCache",
    "Signal",
    "compute_search_matches",
    "CustomThread",
    "IndexingWorker",
    "PipelineWorker",
    "StatsWorker",
    "PROCESS_CLEANUP_TIMEOUT",
    "LogSession",
    "FileBridge",
]

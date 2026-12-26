"""LogSession：单个文件的会话状态（索引、缓存、图层、Worker 管理）。"""

import array
import threading
import uuid
from typing import Optional

from .cache import LRUCache
from .file_watch import FileSnapshot, WatchReader


class LogSession:
    def __init__(self, file_id, path, provider=None, source_path=None):
        self.id = file_id
        # path = 实际读取/索引路径（压缩日志为解压缓存文件）
        self.path = str(path)
        # source_path = 用户打开的原始文件路径（展示/工作区/书签键）
        self.source_path = str(source_path) if source_path else self.path
        self.compressed = self.source_path != self.path
        self.provider = provider
        self.file_obj = None  # type: ignore[assignment]
        self.mmap = None  # type: ignore[assignment]
        self.size = 0
        self.line_offsets = array.array("Q")
        self.watch_baseline: FileSnapshot | None = None
        self.watch_reader: WatchReader | None = None
        self.read_lock = threading.RLock()
        self.closed = False
        self.indexing = False
        self.pending_pipeline = False
        self.instance_id = uuid.uuid4().hex
        self.watch_task = None
        self.analysis_version = 0
        self.watch_analysis_version = -1
        self.watch_dirty = False
        self.watch_status = {
            "fileId": file_id, "sessionId": self.instance_id, "revision": 0, "sequence": 0,
            "generation": 0, "appendedTotal": 0, "state": "ready", "change": "unchanged",
            "rawLineCount": 0, "lineCount": 0, "matchCount": 0, "size": 0,
        }
        self.encoding = "utf-8"
        self.encoding_source = "fallback"
        self.encoding_override = False
        self.json_lines = False
        self.json_field_paths: list[str] = []
        self.json_field_values: dict[str, list[str]] = {}
        self.visible_indices = None
        self.base_visible_indices = None  # 仅图层过滤后的可见集（过滤模式求交的基准）
        self.search_matches = None  # 匹配行的物理行号（有序 array），非视觉索引
        self.layers = []
        self.layer_instances = []  # 处理层实例
        self.rendering_instances = []  # 渲染层实例
        self.search_config = None
        self.layers_hash = None  # 当前图层配置的缓存 key（sync_layers 时计算）
        self.query_hash = None  # 当前搜索配置的缓存 key（搜索请求时计算）
        # 会话级时间范围索引缓存（key = pattern/format）；文件内容变化时清空
        self.time_index_cache = {}
        self._pipeline_from_cache = False  # 本次管线结果来自过滤缓存（写回时跳过）
        self._search_from_cache = False  # 本次搜索匹配来自搜索缓存（写回时跳过）
        # 分层缓存: processing_cache (过滤/转换结果) + rendering_cache (视觉效果)
        # 使用 LRU Cache 防止内存溢出
        self.processing_cache = {}
        self.rendering_cache = LRUCache(max_size=5000)
        self.workers = {}
        # 缓存命中标记：命中后 line_offsets 来自缓存，无需写回
        self.from_cache = False
        # 性能打点：索引线程启动时刻（LOGLAYER_TIMING=1 时使用）
        self.index_t0: Optional[float] = None
        # 性能打点：管线 worker 启动时刻（LOGLAYER_TIMING=1 时使用）
        self.pipeline_t0: Optional[float] = None

    @property
    def cache(self):
        """Backward compatibility - combined view of both caches."""
        return {**self.processing_cache, **dict(self.rendering_cache.items())}

    def close(self, bridge=None):
        with self.read_lock:
            self.closed = True
            indexer = self.workers.get("indexing")
            mapping, handle = self.mmap, self.file_obj
            self.mmap = self.file_obj = self.watch_reader = None
        for name, worker in list(self.workers.items()):
            if bridge:
                bridge._retire_worker(worker)
            else:
                if worker.isRunning():
                    worker.stop()
                    worker.wait()
        self.workers.clear()

        def release():
            if indexer and indexer.isRunning():
                indexer.wait()
            try:
                if mapping is not None:
                    mapping.close()
            finally:
                if handle is not None:
                    handle.close()

        if indexer and indexer.isRunning():
            threading.Thread(target=release, daemon=True).start()
        else:
            release()

    def use_watch_reader(self) -> bool:
        with self.read_lock:
            indexer = self.workers.get("indexing")
            if self.closed or self.file_obj is None or (indexer and indexer.isRunning()):
                return False
            if self.watch_reader is None:
                if self.mmap is not None:
                    self.mmap.close()
                    self.mmap = None
                self.watch_reader = WatchReader(self.file_obj)
            return True

    def read_bytes(self, start: int, end: int, limit: int) -> bytes:
        if self.watch_reader is not None:
            return self.watch_reader.read(start, end, self.size, limit)
        return self.mmap[start:min(end, start + limit)]

"""FileBridge 主类：文件会话管理、索引、管线调度、信号广播。

从原 bridge.py 拆出（refactor-bridge-module）。依赖见包内兄弟模块：
utils/cache/signal/search_matching/workers/session。
"""

import os
import sqlite3
import bisect
import inspect
import mmap
import array
import json
import re
import subprocess
import threading
import time
import platform
from pathlib import Path
import importlib
from concurrent.futures import ThreadPoolExecutor
from typing import Optional

try:
    import tkinter as tk
    from tkinter import filedialog
except ImportError:
    tk = None
    filedialog = None

from loglayer.encoding import (
    DETECTION_SAMPLE_BYTES,
    bom_length,
    decode_bytes,
    detect_encoding,
    get_encoding_info,
    list_encoding_options,
    resolve_encoding,
    scan_line_offsets,
)
from loglayer.json_logs import detect_json_lines
from loglayer.registry import LayerRegistry
from loglayer.vfs import LocalFileProvider
from loglayer.metadata_cache import SqliteMetadataCache, CachedFileIndex
from loglayer.workspace_store import WorkspaceStore
from loglayer.cache_keys import compute_layers_hash, compute_query_hash
from loglayer.layer_state import effectively_enabled_layer_configs
from loglayer.compressed import is_gzip_path, materialize_gzip
from loglayer.text_validation import (
    ConversionOperationService,
    ConversionCancelled,
    cleanup_startup_conversions,
    convert_log_file_snapshot,
    converted_metadata_for,
    inspect_log_file,
    resolve_conversion_output_dir,
)
from loglayer.cache_store import CacheStore
from loglayer.rg_command import build_command
from loglayer.search_mixin import SearchPipeline, BookmarkPipeline
from loglayer.paths import bin_candidates, repo_root

from .signal import Signal
from .bounded_input import BoundedInput
from .file_watch import WatchReader, build_watch_candidate, capture_index_baseline
from .session import LogSession
from .line_content import LineContentView
from .level_stats import LevelStatsService, LOG_LEVELS, scan_log_level_stats
from .rg_process import RgProcess
from .line_reader import LineReader
from .search_matching import compute_search_matches, intersect_sorted_indices
from .utils import (
    timing_start,
    timing,
    resolve_file_path,
    find_rg_binary,
    get_directory_contents,
)
from .workers import (
    PipelineWorker,
    IndexingWorker,
    StatsWorker,
    PROCESS_CLEANUP_TIMEOUT,
)


# 工作区搜索默认排除的噪音目录（依赖/构建产物）。
# 与 --no-ignore-vcs 配合：日志不应被 .gitignore 漏掉，但也无需遍历依赖目录。
WORKSPACE_SEARCH_EXCLUDES = (
    "**/node_modules/**",
    "**/dist/**",
    "**/build/**",
    "**/target/**",
    "**/coverage/**",
    "**/__pycache__/**",
)


class FileBridge(SearchPipeline, BookmarkPipeline):
    fileLoaded = Signal(str, str)
    pipelineFinished = Signal(str, int, int)
    statsFinished = Signal(str, str)
    operationStarted = Signal(str, str)
    operationProgress = Signal(str, str, float)
    operationError = Signal(str, str, str)
    operationStatusChanged = Signal(str, str, int)
    pendingFilesCount = Signal(int)
    frontendReady = Signal()
    workspaceOpened = Signal(str)

    def __init__(self):
        super().__init__()
        self.fileWatchUpdated = Signal(object)
        self._sessions = {}
        # 同一 file_id 的会话安装/关闭串行化；校验等慢操作不在锁内。
        self._session_locks_guard = threading.Lock()
        self._session_locks: dict[str, threading.RLock] = {}
        self._registry = LayerRegistry()
        self._rg_path = self._get_rg_path()
        # VFS 数据源抽象 + SQLite 元数据缓存（惰性初始化，随工作区确定存储位置）
        self._provider = LocalFileProvider()
        self._workspace_dir = None
        self._cache = None
        self._cache_store = None  # 统一缓存层（内存 LRU + SQLite），随 _cache 惰性构建
        # 保护工作区切换与缓存生命周期：避免并发请求关闭正在使用的 SQLite 缓存
        self._workspace_lock = threading.RLock()
        self._cache_size_mb = 2048
        # 文件级级别统计缓存（log-level-stats）：服务持有 cache/latest/inflight/lock
        self._level_stats = LevelStatsService(self._scan_stats_compat)
        # 工作区统一持久化存储（`.loglayer/workspace.db`，惰性初始化随工作区切换）
        self._workspace_store = None
        self._cache_unavailable_dir = None
        self._workspace_store_unavailable_dir = None
        self._ensure_cache()
        # Dynamic worker pool sizing
        self._executor_max_workers = 4
        self.executor = ThreadPoolExecutor(max_workers=self._executor_max_workers)
        self._zombie_workers = []
        self._zombie_cleanup_counter = 0  # 清理计数器
        # 源码运行加载 examples/plugins；安装包由 entry point/用户目录提供插件。
        self._registry.plugin_dir = repo_root() / "examples" / "plugins"
        self._registry.discover_plugins()
        self._conversion_service = ConversionOperationService()
        try:
            cleanup_startup_conversions()
        except Exception as error:
            print(f"[Conversion] Startup cleanup error: {error}")

    def _cache_db_path(self) -> str:
        """缓存数据库路径：一律存工作区 `.loglayer/cache.db`（不用全局目录）。"""
        if self._workspace_dir:
            return os.path.join(self._workspace_dir, ".loglayer", "cache.db")
        return ""

    def _ensure_cache(self) -> None:
        """确保缓存实例存在（惰性初始化 / 工作区已设置）。

        工作区 `.loglayer` 不可创建或数据库无法打开时降级为无缓存并记住该工作区，
        避免打开文件因此失败或后续操作反复重试；切换工作区后重置标记。
        """
        with self._workspace_lock:
            if self._cache is not None and self._cache.db_path:
                return
            if self._cache_unavailable_dir == self._workspace_dir:
                return
            db_path = self._cache_db_path()
            if not db_path:
                # 尚未设置工作区：缓存暂不落地（等 open_file 自动设置后构建）
                return
            try:
                self._cache = SqliteMetadataCache(db_path)
                self._cache.set_cache_size(self._cache_size_mb * 1024 * 1024)
            except (OSError, sqlite3.Error) as e:
                self._cache = None
                self._cache_unavailable_dir = self._workspace_dir
                print(f"[Cache] Workspace cache unavailable ({self._workspace_dir}): {e}")

    def _build_cache(self):
        """按当前工作区构建缓存实例。"""
        return SqliteMetadataCache(self._cache_db_path())

    def set_workspace_dir(self, folder_path: str = None) -> None:
        """切换当前工作区，缓存数据库跟随切换到工作区 `.loglayer/cache.db`。

        相同工作区不重复切换；不同工作区则重建缓存连接（旧数据保留在磁盘）。
        工作区统一存储（`.loglayer/workspace.db`）随工作区一起切换。
        """
        folder_path = os.path.abspath(folder_path) if folder_path else None
        with self._workspace_lock:
            if folder_path == self._workspace_dir:
                return
            self._workspace_dir = folder_path
            self._cache_unavailable_dir = None
            self._workspace_store_unavailable_dir = None
            try:
                if self._cache is not None:
                    self._cache.close()
            except Exception:
                pass
            self._cache = None
            self._cache_store = None  # 统一缓存层随 SQLite 缓存一起重建
            # 废弃旧持久化文件（config.json / 首次迁移的 cache.db）
            if folder_path:
                self._cleanup_legacy_files(folder_path)
            self._ensure_cache()
            if self._cache is not None:
                print(f"[Cache] Workspace cache switched to: {self._cache.db_path}")
            # 工作区统一存储切换
            try:
                if self._workspace_store is not None:
                    self._workspace_store.close()
            except Exception:
                pass
            self._workspace_store = None
            if folder_path:
                self._get_workspace_store(folder_path)
                if self._workspace_store is not None:
                    print(f"[Workspace] Workspace store switched to: {folder_path}")

    def _cleanup_legacy_files(self, folder_path: str) -> None:
        """废弃旧持久化文件：`.loglayer/config.json` 一律删除；`cache.db` 仅首次迁移删除。

        `cache.db` 仍是索引缓存存储位置，仅当工作区尚无 `workspace.db`
        （即新底座首次启动）时删除旧缓存，随后由新底座按需重建，避免每次启动丢缓存。
        """
        try:
            loglayer_dir = os.path.join(folder_path, ".loglayer")
            if not os.path.isdir(loglayer_dir):
                return
            self._remove_legacy_file(
                os.path.join(loglayer_dir, "config.json"), "legacy config.json"
            )
            if not os.path.exists(os.path.join(loglayer_dir, "workspace.db")):
                self._remove_legacy_file(
                    os.path.join(loglayer_dir, "cache.db"),
                    "legacy cache.db (first migration)",
                )
        except Exception as e:
            print(f"[Workspace] Legacy cleanup error: {e}")

    @staticmethod
    def _remove_legacy_file(path: str, label: str) -> None:
        """删除一个旧持久化文件；不存在或删除失败时静默返回。"""
        if not os.path.exists(path):
            return
        try:
            os.remove(path)
            print(f"[Workspace] Removed {label}: {path}")
        except Exception as e:
            print(f"[Workspace] Failed to remove legacy file {path}: {e}")

    def _get_workspace_store(self, folder_path: Optional[str] = None):
        """获取当前工作区的统一存储实例（惰性打开）。

        `folder_path` 为空时使用当前工作区目录；不同工作区则切换连接。
        旧持久化文件清理由 `set_workspace_dir` 负责，此处不做（避免二次删除）。
        工作区不可写时返回 None 并记住失败工作区，避免反复重试。
        """
        with self._workspace_lock:
            root = folder_path or self._workspace_dir
            if not root:
                return None
            root = os.path.abspath(root)
            if self._workspace_store is not None and str(self._workspace_store.root) == root:
                return self._workspace_store
            if self._workspace_store_unavailable_dir == root:
                return None
            if self._workspace_store is not None:
                try:
                    self._workspace_store.close()
                except Exception:
                    pass
            self._workspace_store = None
            try:
                self._workspace_store = WorkspaceStore(root)
            except (OSError, sqlite3.Error) as e:
                self._workspace_store = None
                self._workspace_store_unavailable_dir = root
                print(f"[Workspace] Workspace store unavailable ({root}): {e}")
                return None
            return self._workspace_store

    def _get_cache_store(self):
        """获取统一缓存层实例（惰性构建，复用当前 SQLite 缓存）。

        过滤/搜索计算结果缓存：热数据在内存 LRU、冷数据落 SQLite，
        与 `_cache` 生命周期一致（工作区切换时由 `set_workspace_dir` 重建）。
        """
        with self._workspace_lock:
            if self._cache_store is None and self._cache is not None:
                self._cache_store = CacheStore(self._cache)
            return self._cache_store

    def _current_workspace_store(self, folder_path: Optional[str] = None):
        """切换到指定工作区（可选）并返回其统一存储实例。调用方需持有 workspace_lock。"""
        with self._workspace_lock:
            if folder_path:
                self.set_workspace_dir(folder_path)
            return self._get_workspace_store()

    @staticmethod
    def _to_stored_path(root: Optional[str], abs_path: str) -> str:
        """将绝对路径转为相对工作区根的 POSIX 路径（历史存储形式）。

        工作区内：`os.path.relpath(abs_path, root)` + `Path.as_posix()`（统一 `/` 分隔符）；
        无法相对化（跨盘 relpath 抛 ValueError、结果以 `..` 开头即工作区外、
        或 root 为空）时返回原绝对路径原样存储（读取端 isabs 判断自然兼容）。
        """
        if not root or not abs_path:
            return abs_path
        try:
            rel = os.path.relpath(abs_path, root)
        except ValueError:
            # 跨盘（如 Windows D: vs E:）相对化无意义
            return abs_path
        if rel.startswith(".."):
            # 工作区外（`..` 溢出）或本身以 .. 开头的文件：绝对路径兜底
            return abs_path
        return Path(rel).as_posix()

    # ---------------------------------------------------------------
    # 工作区统一存储 API（布局/书签/设置经 KV，文件历史经 files 表）
    # ---------------------------------------------------------------

    def get_workspace_state(self, key: str, folder_path: Optional[str] = None) -> str:
        """读取一个工作区 KV 状态；不存在返回空字符串。"""
        with self._workspace_lock:
            store = self._current_workspace_store(folder_path)
            if store is None:
                return ""
            return store.get(key) or ""

    def set_workspace_state(self, folder_path: Optional[str], key: str, value: str) -> bool:
        """原子写一个工作区 KV 状态。"""
        try:
            with self._workspace_lock:
                store = self._current_workspace_store(folder_path)
                if store is None:
                    return False
                return store.put(key, value)
        except Exception as e:
            print(f"[Workspace] Error setting state: {e}")
            return False

    def get_workspace_files(self, folder_path: Optional[str] = None) -> list:
        """读取工作区文件历史列表。"""
        with self._workspace_lock:
            store = self._current_workspace_store(folder_path)
            if store is None:
                return []
            return store.get_files()

    def set_workspace_files(self, folder_path: Optional[str], files: list) -> bool:
        """事务写工作区文件历史（写入前将路径相对化存储）。"""
        try:
            with self._workspace_lock:
                store = self._current_workspace_store(folder_path)
                if store is None:
                    return False
                stored_files = []
                for entry in files:
                    stored = dict(entry)
                    stored["path"] = self._to_stored_path(
                        folder_path, stored.get("path") or ""
                    )
                    stored_files.append(stored)
                return store.set_files(stored_files)
        except Exception as e:
            print(f"[Workspace] Error setting files: {e}")
            return False

    def remove_workspace_file(self, folder_path: Optional[str], path: str) -> bool:
        """从工作区文件历史中删除单条记录（幂等，绝对/相对双形式匹配）。

        DB 中存的可能为相对路径（新数据）或绝对路径（旧数据/工作区外兜底），
        调用方传绝对或相对均可命中：先按传入 path 删，再按相对化结果删一次。
        """
        try:
            with self._workspace_lock:
                store = self._current_workspace_store(folder_path)
                if store is None:
                    return False
                store.delete_file(path)
                stored = self._to_stored_path(folder_path, path)
                if stored != path:
                    store.delete_file(stored)
                return True
        except Exception as e:
            print(f"[Workspace] Error removing file: {e}")
            return False

    def get_cache_config(self) -> dict:
        """返回缓存配置与占用情况。"""
        with self._workspace_lock:
            self._ensure_cache()
            if self._cache is None:
                return {"cacheSizeMB": self._cache_size_mb, "totalBytes": 0, "fileCount": 0}
            return {
                "cacheSizeMB": self._cache_size_mb,
                "totalBytes": self._cache.total_bytes(),
                "fileCount": len(self._cache.get_entries()),
            }

    def set_cache_size_mb(self, cache_size_mb: int) -> bool:
        """更新缓存大小（MB）并触发 LRU 淘汰。

        `cache_size_mb` 同时约束三层：SQLite 磁盘存储、偏移数组内存热缓存、
        CacheStore 过滤/搜索内存层（按百分比派生，默认 1%）。
        """
        try:
            with self._workspace_lock:
                self._cache_size_mb = max(1, int(cache_size_mb))
                self._ensure_cache()
                if self._cache is not None:
                    self._cache.set_cache_size(self._cache_size_mb * 1024 * 1024)
                if self._cache_store is not None:
                    mem_bytes = max(1 * 1024 * 1024, self._cache_size_mb * 1024 * 1024 // 100)
                    self._cache_store.set_memory_budget(mem_bytes)
            return True
        except Exception as e:
            print(f"[Cache] set_cache_size error: {e}")
            return False

    def clear_cache(self) -> bool:
        """清空缓存（当前编辑文件除外）。"""
        try:
            self._clear_stats_cache()
            with self._workspace_lock:
                self._ensure_cache()
                if self._cache is None:
                    return True
                protected = {s.path for s in self._sessions.values()}
                for entry in self._cache.get_entries():
                    if entry[0] not in protected:
                        self._cache.invalidate(entry[0])
            return True
        except Exception as e:
            print(f"[Cache] clear error: {e}")
            return False

    def get_worker_config(self) -> dict:
        """Returns current worker pool configuration."""
        return {
            "max_workers": self._executor_max_workers,
            "cpu_count": os.cpu_count() or 4,
        }

    def set_worker_count(self, max_workers: int) -> bool:
        """Dynamically adjust ThreadPoolExecutor size.

        Args:
            max_workers: Number of worker threads (1-32)

        Returns:
            True if successful, False otherwise
        """
        try:
            max_workers = max(1, min(32, int(max_workers)))
            if max_workers == self._executor_max_workers:
                return True

            # Create new executor with updated size
            old_executor = self.executor
            self._executor_max_workers = max_workers
            self.executor = ThreadPoolExecutor(max_workers=max_workers)

            # Shutdown old executor gracefully (don't wait, allow pending tasks to complete)
            old_executor.shutdown(wait=False)

            print(f"[WorkerPool] Adjusted to {max_workers} workers")
            return True
        except Exception as e:
            print(f"[WorkerPool] Failed to adjust worker count: {e}")
            return False

    def get_platform_info(self) -> str:
        """Returns the current operating system name."""
        return platform.system()

    def _retire_worker(self, worker):
        if not worker:
            return
        if worker in self._zombie_workers:
            # 已在待回收列表：缓存命中路径可能残留已退役引用，避免重复入列/重复连接
            return
        try:
            worker.finished.disconnect()
            worker.error.disconnect()
            if hasattr(worker, "progress"):
                worker.progress.disconnect()
        except:
            pass
        worker.stop()
        self._zombie_workers.append(worker)
        worker.finished.connect(lambda *args: self._cleanup_zombie(worker))
        worker.error.connect(lambda *args: self._cleanup_zombie(worker))
        if not worker.isRunning():
            self._cleanup_zombie(worker)
        else:
            # stop() 后 run() 不再 emit finished，由监视线程等待线程退出后回收
            threading.Thread(
                target=self._reap_worker, args=(worker,), daemon=True
            ).start()

    def _reap_worker(self, worker):
        worker.wait(timeout=10)
        self._cleanup_zombie(worker)

    def _cleanup_zombie(self, worker):
        """清理已完成的 zombie worker"""
        if worker in self._zombie_workers:
            self._zombie_workers.remove(worker)
        # 定期清理：每 5 次调用后检查并清理过期的 zombie workers
        self._zombie_cleanup_counter += 1
        if self._zombie_cleanup_counter >= 5:
            self._zombie_cleanup_counter = 0
            # 强制等待已停止的 workers 清理资源
            for w in list(self._zombie_workers):
                if not w.isRunning():
                    w.wait(timeout=0.5)
                    self._zombie_workers.remove(w)
            # 打印警告如果仍有大量僵尸
            if len(self._zombie_workers) > 10:
                print(
                    f"[Warning] {len(self._zombie_workers)} zombie workers still running"
                )

    @staticmethod
    def _encoding_fields(session) -> dict:
        info = get_encoding_info(session.encoding)
        return {
            "encoding": info.id,
            "encodingLabel": info.label,
            "encodingSource": session.encoding_source,
        }

    @staticmethod
    def _file_metadata_fields(session) -> dict:
        metadata = {
            **FileBridge._encoding_fields(session),
            "jsonLines": bool(getattr(session, "json_lines", False)),
            "jsonFieldPaths": list(getattr(session, "json_field_paths", []) or []),
            "jsonFieldValues": {
                path: list(values)
                for path, values in (getattr(session, "json_field_values", {}) or {}).items()
            },
        }
        converted_from = getattr(session, "converted_from", None)
        if isinstance(converted_from, dict):
            metadata["isConverted"] = True
            metadata["convertedFrom"] = converted_from
        return metadata

    @staticmethod
    def _session_prefix_bytes(session, limit: int) -> bytes:
        limit = min(max(limit, 0), session.size)
        if limit <= 0:
            return b""
        if session.mmap is not None:
            return bytes(session.mmap[:limit])
        if session.watch_reader is not None:
            return session.watch_reader.read(0, limit, session.size, limit)
        if session.file_obj is not None:
            position = session.file_obj.tell()
            try:
                session.file_obj.seek(0)
                return session.file_obj.read(limit)
            finally:
                session.file_obj.seek(position)
        return b""

    @classmethod
    def _session_json_lines(cls, session, max_lines: int = 200) -> list[str]:
        size = int(getattr(session, "size", 0) or 0)
        if size <= 0:
            return []
        limit = min(size, 256 * 1024)
        while True:
            data = cls._session_prefix_bytes(session, limit)
            text = decode_bytes(
                data[bom_length(data, session.encoding) :], session.encoding
            )
            lines = [line for line in text.splitlines() if line.strip()]
            if limit < size and lines:
                # 块边界可能截断最后一行，丢弃后继续扩大采样
                lines = lines[:-1]
            if len(lines) >= max_lines or limit >= size or limit >= 4 * 1024 * 1024:
                return lines[:max_lines]
            limit = min(size, limit * 2)

    @classmethod
    def _update_json_metadata(cls, session) -> bool:
        previous = (
            bool(getattr(session, "json_lines", False)),
            tuple(getattr(session, "json_field_paths", []) or []),
            {
                path: list(values)
                for path, values in (getattr(session, "json_field_values", {}) or {}).items()
            },
        )
        info = detect_json_lines(cls._session_json_lines(session))
        session.json_lines = info.is_json_lines
        session.json_field_paths = list(info.field_paths)
        session.json_field_values = {
            path: list(values) for path, values in info.field_values.items()
        }
        return previous != (
            session.json_lines,
            tuple(session.json_field_paths),
            session.json_field_values,
        )

    @staticmethod
    def _session_sample(session) -> bytes:
        if session.size <= 0:
            return b""
        limit = min(session.size, DETECTION_SAMPLE_BYTES)
        if session.mmap is not None:
            return bytes(session.mmap[:limit])
        if session.watch_reader is not None:
            return session.watch_reader.read(0, limit, session.size, limit)
        if session.file_obj is not None:
            position = session.file_obj.tell()
            try:
                session.file_obj.seek(0)
                return session.file_obj.read(limit)
            finally:
                session.file_obj.seek(position)
        return b""

    @staticmethod
    def _scan_session_offsets(session):
        if session.size <= 0:
            return array.array("Q")
        if session.mmap is not None:
            return scan_line_offsets(session.mmap, session.size, session.encoding)
        if session.file_obj is None:
            return array.array("Q")
        mapping = None
        try:
            mapping = mmap.mmap(
                session.file_obj.fileno(), session.size, access=mmap.ACCESS_READ
            )
            return scan_line_offsets(mapping, session.size, session.encoding)
        finally:
            if mapping is not None:
                mapping.close()

    def _get_rg_path(self):
        """定位可用的 ripgrep 二进制；找不到时返回 None（调用方需降级）。"""
        rg_path = find_rg_binary(bin_candidates())
        if rg_path is None:
            print(
                "[Bridge] ripgrep not found in bundled/dev dirs or PATH; "
                "log-level stats will use Python fallback"
            )
        return rg_path

    @staticmethod
    def _open_failure_from_inspection(inspection: dict) -> dict:
        status = inspection.get("status")
        code = {
            "invalid_text": "invalid_text_file",
            "encoding_mismatch": "encoding_mismatch",
            "binary": "binary_file",
        }.get(status, "invalid_log_file")
        return {
            "ok": False,
            "code": code,
            "status": status,
            "inspection": inspection,
        }

    def open_file(self, file_id: str, file_path: str, encoding: str | None = None) -> bool:
        """兼容旧调用方的布尔入口；结构化失败细节由 open_file_detailed 提供。"""
        return bool(self.open_file_detailed(file_id, file_path, encoding).get("ok"))

    def open_file_detailed(
        self, file_id: str, file_path: str, encoding: str | None = None
    ) -> dict:
        t0_open = timing_start()
        try:
            # 解析文件路径（Path 规范化 + 裸文件名基于 cwd 归一化）
            resolved_path = resolve_file_path(file_path)

            if not os.path.exists(resolved_path):
                # 历史路径失效：非静默失败，不自动递归扫描工作区找同名文件
                print(f"[Bridge] File not found: {resolved_path}")
                return {"ok": False, "code": "file_not_found", "status": "not_found"}
            if not os.path.isfile(resolved_path):
                # 目录/特殊文件不是日志文件：拒绝打开且不产生工作区副作用
                print(f"[Bridge] Not a file: {resolved_path}")
                return {"ok": False, "code": "not_a_file", "status": "not_found"}

            # 显式编码提前校验：无效编码必须在任何解压/缓存副作用之前失败
            requested_encoding = None if encoding in (None, "", "auto") else encoding
            if requested_encoding is not None:
                try:
                    get_encoding_info(requested_encoding)
                except ValueError as error:
                    print(f"[Bridge] Invalid encoding: {error}")
                    return {
                        "ok": False,
                        "code": "invalid_encoding",
                        "status": "invalid_encoding",
                    }

            source_path = resolved_path
            read_path = source_path
            if is_gzip_path(source_path):
                # 解压缓存写到目标工作区目录但不提前切换工作区状态，失败不留持久化副作用
                target_workspace = self._workspace_dir or os.path.dirname(resolved_path)
                try:
                    read_path = materialize_gzip(source_path, target_workspace)
                except Exception as error:
                    print(f"[Compressed] Failed to decompress {source_path}: {error}")
                    return {
                        "ok": False,
                        "code": "compressed_file_invalid",
                        "status": "invalid_compressed",
                    }

            # 完整严格校验必须在改变任何会话/工作区/缓存状态之前完成。
            try:
                inspection = inspect_log_file(read_path, requested_encoding)
            except ValueError as error:
                print(f"[Bridge] Invalid encoding: {error}")
                return {
                    "ok": False,
                    "code": "invalid_encoding",
                    "status": "invalid_encoding",
                }
            if inspection.get("status") != "valid":
                return self._open_failure_from_inspection(inspection)

            # 校验通过后才替换旧会话，失败打开不会破坏当前已打开文件。
            self.close_file(file_id)

            session = LogSession(
                file_id, read_path, self._provider, source_path=source_path
            )
            timing("open_file.entry", file_id, t0_open)
            session.file_obj, session.mmap, session.size = self._provider.open_session_mapping(
                read_path
            )
            converted = converted_metadata_for(source_path)
            if converted:
                session.converted_from = converted["convertedFrom"]
            session.encoding = inspection["encoding"]
            session.encoding_source = inspection.get("encodingSource") or (
                "user" if requested_encoding is not None else "fallback"
            )
            session.encoding_override = requested_encoding is not None

            # 仅在文件成功打开且编码有效后切换工作区/缓存，失败路径不留持久化副作用。
            # 锁内完成工作区初始化与缓存查询：防止并发自动保存切换工作区关闭本请求的缓存连接。
            with self._workspace_lock:
                if not self._workspace_dir:
                    workspace_target = os.path.dirname(resolved_path)
                    if converted:
                        source_path_for_workspace = converted["convertedFrom"].get("sourcePath")
                        if source_path_for_workspace:
                            workspace_target = os.path.dirname(source_path_for_workspace)
                    self.set_workspace_dir(workspace_target)
                self._ensure_cache()
                self._update_json_metadata(session)

                # 缓存查找：命中 → 直接取已反序列化偏移（内存/磁盘两级），跳过重新扫描
                t0_lookup = timing_start()
                cache = self._cache
                offsets = (
                    cache.get_offsets(read_path, session.encoding)
                    if cache is not None
                    else None
                )
            timing("open_file.cache_lookup", file_id, t0_lookup, f"hit={offsets is not None}")
            if offsets is not None:
                t0_hit = timing_start()
                # 缓存数组可被其他会话引用，监视追加只允许修改会话自己的偏移表。
                session.line_offsets = offsets[:]
                session.from_cache = True
                # 旧缓存只验证大小，不能作为追加监视的已知内容基线。
                self._register_session(file_id, session)
                print(f"[Cache] Hit: {source_path} ({len(session.line_offsets)} lines)")
                self.restore_bookmarks(file_id)
                self.fileLoaded.emit(
                    file_id,
                    json.dumps(
                        {
                            "name": self._provider.get_name(source_path),
                            "size": session.size,
                            "lineCount": len(session.line_offsets),
                            "path": source_path,
                            **self._file_metadata_fields(session),
                        }
                    ),
                )
                timing("open_file.cache_hit", file_id, t0_hit)
                return {
                    "ok": True,
                    "fileId": file_id,
                    "encoding": session.encoding,
                    "encodingSource": session.encoding_source,
                    "cacheHit": True,
                }

            if session.size == 0:
                session.watch_baseline = capture_index_baseline(session.file_obj, 0)
                session.line_offsets = array.array("Q")
                self._register_session(file_id, session)
                self.restore_bookmarks(file_id)
                self.fileLoaded.emit(
                    file_id,
                    json.dumps(
                        {
                            "name": self._provider.get_name(source_path),
                            "size": 0,
                            "lineCount": 0,
                            "path": source_path,
                            **self._file_metadata_fields(session),
                        }
                    ),
                )
                timing("open_file.cache_hit", file_id, t0_open, "empty-file")
                return {
                    "ok": True,
                    "fileId": file_id,
                    "encoding": session.encoding,
                    "encodingSource": session.encoding_source,
                    "cacheHit": True,
                }

            t0_miss = timing_start()
            watch_baseline = capture_index_baseline(session.file_obj, session.size)
            session.indexing = True
            self._register_session(file_id, session)
            self.restore_bookmarks(file_id)
            self.operationStarted.emit(file_id, "indexing")

            # 单阶段完整索引（无 preview）
            worker = IndexingWorker(
                session.mmap or session.file_obj,
                session.size,
                read_path,
                encoding=session.encoding,
            )
            session.workers["indexing"] = worker
            worker.finished.connect(
                lambda offsets: self._on_indexing_finished(
                    file_id, offsets, expected_session=session, watch_baseline=watch_baseline
                )
            )
            worker.progress.connect(
                lambda p: self.operationProgress.emit(file_id, "indexing", p)
            )
            worker.error.connect(
                lambda e: self._on_indexing_error(
                    file_id, e, expected_session=session
                )
            )
            timing("open_file.cache_miss", file_id, t0_miss)
            session.index_t0 = timing_start()
            worker.start()
            return {
                "ok": True,
                "fileId": file_id,
                "encoding": session.encoding,
                "encodingSource": session.encoding_source,
                "cacheHit": False,
            }
        except Exception as e:
            print(f"[Bridge] Error opening file: {e}")
            return {"ok": False, "code": "open_failed", "status": "error"}

    def start_log_conversion(
        self,
        file_path: str,
        encoding: str | None = None,
        policy_id: str | None = None,
        snapshot: dict | None = None,
    ) -> dict:
        """提交非法文本日志的后台转换；确认前不写任何派生文件。"""
        from loglayer.text_validation import DEFAULT_POLICY_ID, POLICIES

        policy = policy_id or DEFAULT_POLICY_ID
        if policy not in POLICIES:
            return {"ok": False, "code": "unsupported_policy", "status": "invalid_request"}
        resolved_path = resolve_file_path(file_path)
        if not os.path.isfile(resolved_path):
            return {"ok": False, "code": "file_not_found", "status": "not_found"}
        if snapshot is None:
            try:
                inspection = inspect_log_file(resolved_path, encoding)
            except ValueError:
                return {"ok": False, "code": "invalid_encoding", "status": "invalid_encoding"}
            if inspection.get("status") != "invalid_text" or not inspection.get("convertible"):
                return {
                    "ok": False,
                    "code": "not_convertible",
                    "status": inspection.get("status"),
                    "inspection": inspection,
                }
            snapshot = inspection["snapshot"]
            encoding = inspection.get("encoding") or encoding
        else:
            if not isinstance(snapshot, dict):
                return {"ok": False, "code": "invalid_snapshot", "status": "invalid_request"}
            try:
                cutoff = int(snapshot.get("cutoffByte", -1))
                digest = str(snapshot.get("sha256", ""))
            except (TypeError, ValueError):
                return {"ok": False, "code": "invalid_snapshot", "status": "invalid_request"}
            if (
                cutoff < 0
                or len(digest) != 64
                or any(ch not in "0123456789abcdefABCDEF" for ch in digest)
            ):
                return {"ok": False, "code": "invalid_snapshot", "status": "invalid_request"}
            try:
                get_encoding_info(encoding or "utf-8")
            except ValueError:
                return {"ok": False, "code": "invalid_encoding", "status": "invalid_encoding"}
            encoding = encoding or "utf-8"
            try:
                inspection = inspect_log_file(resolved_path, encoding)
            except ValueError:
                return {"ok": False, "code": "invalid_encoding", "status": "invalid_encoding"}
            except Exception as error:
                print(f"[Conversion] Inspect error: {error}")
                return {"ok": False, "code": "conversion_check_failed", "status": "error"}
            if inspection.get("status") != "invalid_text" or not inspection.get("convertible"):
                return {
                    "ok": False,
                    "code": "not_convertible",
                    "status": inspection.get("status"),
                    "inspection": inspection,
                }
        try:
            output_dir = resolve_conversion_output_dir(resolved_path)
        except OSError as error:
            print(f"[Conversion] Output directory unavailable: {error}")
            return {"ok": False, "code": "output_unavailable", "status": "error"}
        try:
            operation = self._conversion_service.submit(
                resolved_path,
                snapshot,
                encoding,
                policy,
                output_dir,
                progress_callback=lambda op_id, phase, fraction: self.operationProgress.emit(
                    op_id, phase, fraction
                ),
            )
        except RuntimeError:
            return {"ok": False, "code": "conversion_queue_full", "status": "busy"}
        return {"ok": True, "operation": operation}

    def get_log_conversion(self, operation_id: str) -> dict | None:
        return self._conversion_service.get(operation_id)

    def cancel_log_conversion(self, operation_id: str) -> dict | None:
        return self._conversion_service.cancel(operation_id)

    def shutdown_conversions(self) -> None:
        self._conversion_service.shutdown()

    def _on_indexing_error(self, file_id, error, *, expected_session=None):
        session = self._sessions.get(file_id)
        if (
            session is not None
            and not session.closed
            and (expected_session is None or session is expected_session)
        ):
            session.indexing = False
            session.pending_pipeline = False
        self.operationError.emit(file_id, "indexing", error)

    def _on_indexing_finished(self, file_id, result, *, expected_session=None, watch_baseline=None):
        t0 = timing_start()
        # Handle both old format (list) and new format (dict with partial support)
        if isinstance(result, dict):
            offsets = result.get("offsets", result)
            is_partial = result.get("partial", False)
            # Use line_count if provided, otherwise calculate from offsets
            line_count = (
                result.get("lineCount")
                or result.get("line_count")
                or result.get("total")
                or len(offsets)
            )
        else:
            offsets = result
            is_partial = False
            line_count = len(offsets)

        if file_id not in self._sessions:
            return
        session = self._sessions[file_id]
        if session.closed or (expected_session is not None and session is not expected_session):
            return
        if not is_partial:
            session.watch_baseline = watch_baseline

        # Update offsets - for partial, we still need to set what we have
        if offsets:
            session.line_offsets = offsets
            session.time_index_cache.clear()
        session.visible_indices = None
        session.base_visible_indices = None
        session.processing_cache.clear()
        session.rendering_cache.clear()

        source_path = session.source_path
        name = (
            session.provider.get_name(source_path)
            if session.provider
            else Path(source_path).name
        )

        # 在 emit fileLoaded 之前完成所有依赖 session mmap/file_obj 的快照工作：
        # 订阅者/并发 close_file 可能在回调中关闭会话并清空 mmap，导致快照失败。
        from_cache = getattr(session, "from_cache", False)
        path = session.path
        offsets_snapshot = session.line_offsets
        source_encoding = session.encoding
        source_size = session.size
        cache = self._cache
        file_hash = None if from_cache else self._snapshot_file_hash(session)
        if not from_cache and file_hash is not None and cache is not None:
            cache.cache_offsets_memory(
                path,
                offsets_snapshot[:],
                source_encoding,
                file_hash=file_hash,
            )

        # Emit fileLoaded with line count info（先通知前端，缓存写回放后台，避免阻塞打开）
        self.fileLoaded.emit(
            file_id,
            json.dumps(
                {
                    "name": name,
                    "size": source_size,
                    "lineCount": line_count,
                    "path": source_path,
                    **self._file_metadata_fields(session),
                }
            ),
        )
        timing(
            "indexing.finished", file_id, getattr(session, "index_t0", None),
            f"lines={line_count}",
        )
        timing("indexing.notify", file_id, t0)

        # fileLoaded 发出后再解除延迟并执行期间积压的管线/刷新，保证 signal 顺序
        with session.read_lock:
            if not session.closed and self._sessions.get(file_id) is session:
                session.indexing = False
                has_pending = session.pending_pipeline
                session.pending_pipeline = False
                if has_pending:
                    self._start_pipeline(file_id, session.layer_instances)

        # 未命中缓存：后台写回 SQLite（序列化+压缩耗时，不阻塞 fileLoaded）。
        # 全部使用 emit 前捕获的快照值，不再访问可能已关闭的 session。
        if not from_cache and file_hash is not None and cache is not None:
            threading.Thread(
                target=self._write_cache,
                args=(path, offsets_snapshot, source_encoding),
                kwargs={
                    "file_hash": file_hash,
                    "file_size": source_size,
                    "cache": cache,
                },
                daemon=True,
            ).start()

    @staticmethod
    def _snapshot_file_hash(session) -> str | None:
        """从本次索引读取的 mmap/句柄快照计算哈希，避免路径后续变化污染缓存。"""
        try:
            if session.size <= 0:
                return None
            if session.mmap is not None:
                return SqliteMetadataCache.compute_file_hash_from_mapping(
                    session.mmap, session.size
                )
            if session.file_obj is not None:
                return SqliteMetadataCache.compute_file_hash_from_handle(
                    session.file_obj, session.size
                )
        except (OSError, ValueError, BufferError):
            return None
        return None

    def _write_cache(
        self,
        file_path: str,
        offsets,
        encoding: str = "utf-8",
        *,
        file_hash: str | None = None,
        file_size: int | None = None,
        cache=None,
    ) -> None:
        """将行偏移索引分块压缩后写入 SQLite 缓存，并触发 LRU 淘汰。

        file_hash/file_size 为索引快照元数据；若当前文件已变化则跳过写入，
        避免把旧偏移打上新文件的哈希。
        cache 为发起写回时捕获的工作区 cache 实例；若执行时工作区已切换
        （当前 self._cache 已替换），丢弃写回，避免把旧工作区索引写入新工作区。
        """
        target_cache = cache if cache is not None else self._cache
        if target_cache is None:
            return
        if cache is not None and target_cache is not self._cache:
            return
        try:
            if file_hash is None or file_size is None:
                file_hash = SqliteMetadataCache.compute_file_hash(file_path)
                file_size = os.path.getsize(file_path)
            else:
                if os.path.getsize(file_path) != file_size:
                    return
                if SqliteMetadataCache.compute_file_hash(file_path) != file_hash:
                    return
            blob = SqliteMetadataCache.serialize_offsets(list(offsets))
            index = CachedFileIndex(
                file_hash=file_hash,
                line_count=len(offsets),
                offsets_blob=blob,
                file_size=file_size,
                encoding=encoding,
            )
            target_cache.put(file_path, index)
            # 当前编辑中的文件豁免淘汰
            protected = {s.path for s in self._sessions.values()}
            target_cache.enforce_limit(protected=protected)
        except Exception as e:
            print(f"[Cache] Write error: {e}")

    def sync_all(self, file_id: str, layers_json: str, search_json: str) -> bool:
        """Legacy API - delegates to sync_layers for backward compatibility"""
        return self.sync_layers(file_id, layers_json, search_json)

    def _merge_system_layers(self, session, new_layers: list) -> list:
        """保持 session 中既有的系统托管图层（如书签）不被前端同步覆盖"""
        system_layers = [
            l for l in session.layers if isinstance(l, dict) and l.get("isSystemManaged")
        ]
        incoming_ids = {l.get("id") for l in new_layers}
        for sl in system_layers:
            if sl.get("id") not in incoming_ids:
                new_layers.append(sl)
        return new_layers

    @staticmethod
    def _parse_incoming_layers(layers_json: str) -> list:
        """校验前端图层 payload：必须是对象数组，且每项含非空 type。"""
        incoming = json.loads(layers_json)
        if not isinstance(incoming, list):
            raise ValueError("layers_json must be a JSON array")
        for l_conf in incoming:
            if not isinstance(l_conf, dict):
                raise ValueError("layer entry must be an object")
            layer_type = l_conf.get("type")
            if not isinstance(layer_type, str) or not layer_type:
                raise ValueError("layer entry missing type")
        return incoming

    @staticmethod
    def _parse_incoming_search(search_json: str | None) -> dict | None:
        """校验前端搜索 payload：空/null/对象；字段类型必须匹配搜索配置。"""
        if not search_json:
            return None
        incoming = json.loads(search_json)
        if incoming is None:
            return None
        if not isinstance(incoming, dict):
            raise ValueError("search_json must be a JSON object or null")
        if "query" in incoming and not isinstance(incoming["query"], str):
            raise ValueError("search query must be a string")
        for field in ("regex", "caseSensitive", "wholeWord"):
            if field in incoming and not isinstance(incoming[field], bool):
                raise ValueError(f"search {field} must be a boolean")
        if "mode" in incoming and incoming["mode"] not in ("highlight", "filter"):
            raise ValueError("search mode must be highlight or filter")
        return incoming

    def sync_layers(self, file_id: str, layers_json: str, search_json: str) -> bool:
        session = self._sessions.get(file_id)
        if session is None:
            return False
        with session.read_lock:
            return self._sync_layers(file_id, layers_json, search_json)

    def _sync_layers(self, file_id: str, layers_json: str, search_json: str) -> bool:
        """
        同步处理层配置。
        触发完整的 PipelineWorker 重新计算可见行。
        """
        if file_id not in self._sessions:
            return False
        session = self._sessions[file_id]
        try:
            incoming = self._parse_incoming_layers(layers_json)
            next_layers = self._merge_system_layers(session, incoming)
            next_search = self._parse_incoming_search(search_json)

            # 相同配置的重复同步（例如 watch 更新 lineCount 后 useSearch 再次
            # syncAll）不应递增 analysis_version 或触发全量重算。
            old_search_hash = (
                compute_query_hash(session.search_config, session.encoding)
                if session.search_config
                else ""
            )
            new_search_hash = (
                compute_query_hash(next_search, session.encoding) if next_search else ""
            )
            if (
                session.watch_reader is not None
                and compute_layers_hash(session.layers, session.encoding)
                == compute_layers_hash(next_layers, session.encoding)
                and old_search_hash == new_search_hash
            ):
                return True

            # 先构建全部实例再提交状态：任一图层配置异常时不破坏现有会话
            next_layer_instances = []
            next_rendering_instances = []
            for l_conf in effectively_enabled_layer_configs(next_layers):
                inst = self._registry.create_layer_instance(
                    l_conf["type"], l_conf["config"]
                )
                if inst:
                    inst.id = l_conf.get("id")
                    # 根据类别分类
                    if self._registry.is_rendering_layer(l_conf["type"]):
                        next_rendering_instances.append(inst)
                    else:
                        next_layer_instances.append(inst)

            session.layers = next_layers
            session.search_config = next_search
            session.layer_instances = next_layer_instances
            session.rendering_instances = next_rendering_instances

            # 只传递处理层给 Pipeline
            self._start_pipeline(file_id, session.layer_instances)
            return True
        except Exception as e:
            print(f"[Bridge] Sync layers error: {file_id}: {e}")
            self.operationError.emit(file_id, "sync", str(e))
            if not getattr(session, "indexing", False):
                self.operationStatusChanged.emit(file_id, "ready", 100)
            return False

    def _emit_refresh_signal(self, file_id: str):
        """Emit pipeline finished signal with current indices count.

        Used by sync_decorations and bookmark operations for lightweight refresh.
        """
        if file_id not in self._sessions:
            return
        session = self._sessions[file_id]
        if getattr(session, "indexing", False):
            session.pending_pipeline = True
            return
        indices_len = (
            len(session.visible_indices)
            if session.visible_indices is not None
            else len(session.line_offsets)
        )
        matches_len = (
            len(session.search_matches) if session.search_matches is not None else 0
        )
        self.pipelineFinished.emit(file_id, indices_len, matches_len)

    def sync_decorations(self, file_id: str, layers_json: str) -> bool:
        """
        同步渲染层配置。
        只刷新渲染缓存，不重新计算可见行。
        这是一个轻量级操作，用于快速响应高亮/行背景等变更。
        """
        session = self._sessions.get(file_id)
        if session is None:
            return False
        # 与 close_file/sync_layers/读取路径共用会话读锁：避免关闭后继续提交状态或启动统计 worker。
        with session.read_lock:
            if session.closed or self._sessions.get(file_id) is not session:
                return False
            return self._sync_decorations_locked(session, layers_json)

    def _sync_decorations_locked(self, session, layers_json: str) -> bool:
        file_id = session.id
        try:
            incoming = self._parse_incoming_layers(layers_json)
            next_layers = self._merge_system_layers(session, incoming)

            # 先构建新的渲染层实例，成功后再提交，避免异常 payload 破坏现有状态
            next_rendering_instances = []
            for l_conf in effectively_enabled_layer_configs(next_layers):
                if self._registry.is_rendering_layer(l_conf["type"]):
                    inst = self._registry.create_layer_instance(
                        l_conf["type"], l_conf["config"]
                    )
                    if inst:
                        inst.id = l_conf.get("id")
                        next_rendering_instances.append(inst)

            session.layers = next_layers
            session.rendering_instances = next_rendering_instances

            # 索引期间延迟刷新与统计，待 fileLoaded 后统一触发，避免提前发出 0 行信号
            if getattr(session, "indexing", False):
                session.rendering_cache.clear()
                session.pending_pipeline = True
                return True

            # 退役旧统计 worker，避免连续同步时进程/线程累积与过期统计覆盖
            self._retire_worker(session.workers.pop("stats", None))

            # 清除渲染缓存（轻量级操作，只影响视觉效果）
            session.rendering_cache.clear()

            # 发送刷新信号 (不改变可见行数)
            self._emit_refresh_signal(file_id)

            # 更新统计（仅针对有查询的渲染层）
            if any(
                hasattr(inst, "query") and inst.query
                for inst in session.rendering_instances
            ):
                stat_worker = StatsWorker(
                    self._rg_path,
                    session.rendering_instances,
                    session.path,
                    len(session.line_offsets),
                    session.search_config,
                    encoding=session.encoding,
                )
                session.workers["stats"] = stat_worker
                stat_worker.finished.connect(
                    lambda stats: self.statsFinished.emit(file_id, stats)
                )
                stat_worker.start()

            return True
        except Exception as e:
            print(f"[Bridge] Sync decorations error: {file_id}: {e}")
            return False

    def _start_pipeline(self, file_id, layer_instances):
        t0 = timing_start()
        if file_id not in self._sessions:
            return
        session = self._sessions[file_id]
        if getattr(session, "indexing", False):
            # 索引尚未完成（行偏移为空/不完整）：延迟到 _on_indexing_finished 后执行
            session.pending_pipeline = True
            return
        session.pending_pipeline = False
        session.analysis_version += 1
        if session.watch_reader is not None:
            session.watch_dirty = True
            self.check_file_watch(file_id)
            return
        self._retire_worker(session.workers.pop("pipeline", None))
        self._retire_worker(session.workers.pop("stats", None))
        timing("pipeline.start", file_id, t0)

        has_search = bool(session.search_config and session.search_config.get("query"))
        # 管线结果缓存绑定本次索引快照；文件在管线期间变化时缓存会在下次读取失效。
        session.pipeline_file_hash = self._snapshot_file_hash(session)

        # 过滤/搜索缓存：同文件同配置命中则跳过对应计算
        cache_hit = False
        cached_visible = None
        search_hit = False
        cached_matches = None
        session._pipeline_from_cache = False
        session._search_from_cache = False
        t0_cache = timing_start()
        with self._workspace_lock:
            cache_store = self._get_cache_store()
            if cache_store is not None and layer_instances:
                session.layers_hash = compute_layers_hash(session.layers, session.encoding)
                cache_hit, cached_visible = cache_store.get_pipeline(
                    session.path, session.layers_hash
                )
            else:
                session.layers_hash = None
            if cache_store is not None and has_search:
                session.query_hash = compute_query_hash(
                    session.search_config, session.encoding
                )
                search_hit, cached_matches = cache_store.get_search(
                    session.path, session.query_hash
                )
            else:
                session.query_hash = None
        timing(
            "pipeline.cache_lookup", file_id, t0_cache,
            f"filter_hit={cache_hit} search_hit={search_hit}",
        )

        if cache_hit and search_hit:
            # 双命中：过滤与搜索均恢复自缓存，无 worker
            session.base_visible_indices = cached_visible
            session.visible_indices = cached_visible
            session.search_matches = cached_matches
            session.processing_cache.clear()
            session.rendering_cache.clear()
            session._pipeline_from_cache = True
            session._search_from_cache = True
            self._apply_search_filter(session)
            indices_len = (
                len(session.visible_indices)
                if session.visible_indices is not None
                else len(session.line_offsets)
            )
            matches_len = (
                len(session.search_matches) if session.search_matches is not None else 0
            )
            self.pipelineFinished.emit(file_id, indices_len, matches_len)
            self.operationStatusChanged.emit(file_id, "ready", 100)
            timing("pipeline.worker_start", file_id, t0, "mode=cache-both")
        elif cache_hit:
            # 过滤缓存命中：恢复可见行集，清缓存；有搜索词则仅计算搜索匹配
            session.base_visible_indices = cached_visible
            session.visible_indices = cached_visible
            session.processing_cache.clear()
            session.rendering_cache.clear()
            session._pipeline_from_cache = True
            if has_search:
                self.operationStarted.emit(file_id, "pipeline")
                worker = PipelineWorker(
                    self._rg_path,
                    session.path,
                    [],
                    session.search_config,
                    skip_filter=True,
                    precomputed_visible=cached_visible,
                    encoding=session.encoding,
                )
                session.workers["pipeline"] = worker
                worker.finished.connect(
                    lambda indices, matches: self._on_pipeline_finished(
                        file_id, indices, matches
                    )
                )
                worker.error.connect(
                    lambda e: self.operationError.emit(file_id, "pipeline", e)
                )
                session.pipeline_t0 = timing_start()
                worker.start()
                timing("pipeline.worker_start", file_id, t0, "mode=filter-cache-search")
            else:
                session.search_matches = None
                self._apply_search_filter(session)
                indices_len = (
                    len(session.visible_indices)
                    if session.visible_indices is not None
                    else len(session.line_offsets)
                )
                self.pipelineFinished.emit(file_id, indices_len, 0)
                self.operationStatusChanged.emit(file_id, "ready", 100)
                timing("pipeline.worker_start", file_id, t0, "mode=filter-cache")
        elif not layer_instances and not has_search:
            session.visible_indices = None
            session.base_visible_indices = None
            session.search_matches = None
            session.processing_cache.clear()
            session.rendering_cache.clear()
            self.pipelineFinished.emit(file_id, len(session.line_offsets), 0)
            self.operationStatusChanged.emit(file_id, "ready", 100)
            timing("pipeline.worker_start", file_id, t0, "mode=empty")
        else:
            # 搜索命中：匹配来自缓存（precomputed_matches 透传），写回时跳过避免重复计数
            session._search_from_cache = search_hit
            self.operationStarted.emit(file_id, "pipeline")
            line_reader = LineReader(
                session.line_offsets,
                session.size,
                read_bytes=session.read_bytes,
                mmap_obj=session.mmap,
                encoding=session.encoding,
            )
            worker = PipelineWorker(
                self._rg_path,
                session.path,
                layer_instances,
                session.search_config,
                precomputed_matches=cached_matches if search_hit else None,
                line_reader=line_reader,
                time_index_cache=session.time_index_cache,
                encoding=session.encoding,
            )
            session.workers["pipeline"] = worker
            worker.finished.connect(
                lambda indices, matches: self._on_pipeline_finished(
                    file_id, indices, matches
                )
            )
            worker.error.connect(
                lambda e: self.operationError.emit(file_id, "pipeline", e)
            )
            session.pipeline_t0 = timing_start()
            worker.start()
            timing("pipeline.worker_start", file_id, t0, "mode=compute")
        if any(
            l.get("type") in ["HIGHLIGHT", "FILTER", "LEVEL"]
            for l in effectively_enabled_layer_configs(session.layers)
        ) or has_search:
            stat_worker = StatsWorker(
                self._rg_path,
                session.layer_instances,
                session.path,
                len(session.line_offsets),
                session.search_config,
                encoding=session.encoding,
            )
            session.workers["stats"] = stat_worker
            stat_worker.finished.connect(
                lambda stats: self.statsFinished.emit(file_id, stats)
            )
            stat_worker.start()
        else:
            self.statsFinished.emit(file_id, json.dumps({}))

    def get_layer_registry(self) -> str:
        return json.dumps(self._registry.get_all_types())

    def get_open_file_ids(self) -> list[str]:
        """返回当前未关闭会话的 file_id 列表（供前端重连对账）。"""
        return sorted(
            fid
            for fid, session in list(self._sessions.items())
            if not getattr(session, "closed", False)
        )

    def get_diagnostics(self) -> str:
        """诊断接口（可观测，3.4）：缓存命中统计 + 各文件最近管线阶段耗时。"""
        with self._workspace_lock:
            cache_store = self._get_cache_store()
            stats = cache_store.get_stats() if cache_store is not None else {}
        stats_cache = self._level_stats.snapshot()
        sessions_info = {}
        # 先复制会话表条目，避免并发 open/close 修改 _sessions 时遍历抛 RuntimeError
        for fid, session in list(self._sessions.items()):
            # 锁内一次性读取属性到局部变量，避免管线提交在 is not None 与 len 之间置空
            with session.read_lock:
                worker = session.workers.get("pipeline")
                timing = getattr(worker, "timing", None) if worker else None
                matches = session.search_matches
                visible = session.visible_indices
                sessions_info[fid] = {
                    "path": getattr(session, "path", ""),
                    "timing": dict(timing) if timing else {},
                    "matches": len(matches) if matches is not None else 0,
                    "visible": len(visible) if visible is not None else None,
                }
        return json.dumps(
            {
                "cache_stats": stats,
                "stats_cache": stats_cache,
                "sessions": sessions_info,
            }
        )

    @property
    def _stats_cache(self) -> dict:
        """兼容诊断/测试：统计缓存内容（只读视图）。"""
        return self._level_stats.cache

    @property
    def _stats_cache_limit(self) -> int:
        return self._level_stats.cache_limit

    @_stats_cache_limit.setter
    def _stats_cache_limit(self, value: int) -> None:
        self._level_stats.cache_limit = value

    def _scan_log_level_stats(self, file_path: str, encoding: str = "utf-8") -> dict:
        """单次 rg 扫描（委托 level_stats，保留 monkeypatch 接缝）。"""
        return scan_log_level_stats(self._rg_path, file_path, encoding)

    def _scan_stats_compat(self, file_path: str, encoding: str = "utf-8") -> dict:
        scan = self._scan_log_level_stats
        try:
            inspect.signature(scan).bind(file_path, encoding)
        except (TypeError, ValueError):
            return scan(file_path)
        return scan(file_path, encoding)

    def update_log_level_stats_append(
        self,
        file_path: str,
        old_size: int,
        new_size: int,
        handle,
        encoding: str = "utf-8",
    ) -> bool:
        """合并追加区间的级别计数；委托 LevelStatsService。"""
        return self._level_stats.append(
            file_path, old_size, new_size, handle, encoding=encoding
        )

    def _calculate_log_level_stats(self, file_path: str, encoding: str = "utf-8") -> dict:
        """计算文件级级别统计（按行计，带缓存与并发去重）。"""
        # rg 不可用（未找到二进制 / 路径失效）时返回全 0 并告警，
        # 不做慢速替代（大文件逐行统计违反性能红线）；错误结果不缓存。
        if not self._rg_path or not os.path.isfile(self._rg_path):
            print(
                "[LogLevelStats] rg unavailable, returning zero stats "
                f"for {file_path}"
            )
            return {level: 0 for level in LOG_LEVELS}
        return self._level_stats.get(file_path, encoding)

    def invalidate_stats(self, file_path: str) -> None:
        """失效指定文件的统计缓存（供 live-tail 追加/截断后调用）。"""
        self._level_stats.invalidate(file_path)

    def _clear_stats_cache(self) -> None:
        """清空统计缓存与在途记录（供 /api/cache/clear 调用）。"""
        self._level_stats.clear()

    def get_log_level_stats(self, file_id: str) -> str:
        """Get log level statistics for a file"""
        if file_id not in self._sessions:
            return json.dumps({})

        t0 = timing_start()
        session = self._sessions[file_id]
        stats = self._calculate_log_level_stats(session.path, session.encoding)
        timing("stats.total", file_id, t0)
        return json.dumps(stats)

    def search_workspace(
        self,
        root: str,
        query: str,
        regex: bool = False,
        case_sensitive: bool = False,
        whole_word: bool = False,
        max_results: int = 1000,
    ) -> dict:
        """使用 ripgrep 搜索整个工作区，按文件分组返回匹配行。"""
        if not root or not os.path.isdir(root):
            return {"error": "工作区目录不存在"}
        if not query:
            return {"files": [], "total": 0, "truncated": False}
        if not self._rg_path or not os.path.isfile(self._rg_path):
            return {"error": "ripgrep 不可用"}
        try:
            limit = max(1, min(int(max_results), 5000))
        except (TypeError, ValueError):
            limit = 1000
        cmd = build_command(
            self._rg_path,
            query,
            regex=regex,
            case_sensitive=case_sensitive,
            whole_word=whole_word,
            json_output=True,
            target=root,
            # 日志常被 .gitignore 排除：工作区搜索必须包含这些文件，否则静默漏结果
            no_ignore_vcs=True,
            exclude_globs=WORKSPACE_SEARCH_EXCLUDES,
        )

        files: dict[str, dict] = {}
        total = 0
        truncated = False
        started = time.monotonic()
        try:
            with RgProcess(
                cmd,
                stderr=subprocess.PIPE,
                text=True,
                encoding="utf-8",
                errors="replace",
            ) as rg:
                assert rg.stdout is not None
                for raw in rg.stdout:
                    try:
                        event = json.loads(raw)
                    except json.JSONDecodeError:
                        continue
                    if event.get("type") != "match":
                        continue
                    if total >= limit:
                        truncated = True
                        break
                    data = event.get("data") or {}
                    path_info = data.get("path") or {}
                    path = path_info.get("text")
                    line_number = data.get("line_number")
                    lines = data.get("lines") or {}
                    content = (lines.get("text") or "").rstrip("\r\n")
                    if not path or not isinstance(line_number, int):
                        continue
                    absolute = os.path.abspath(path)
                    entry = files.setdefault(
                        absolute,
                        {
                            "path": absolute,
                            "name": os.path.basename(absolute),
                            "matches": [],
                        },
                    )
                    entry["matches"].append(
                        {"line": line_number, "content": content}
                    )
                    total += 1
                if truncated:
                    rg.finish(cancelled=True, check=False)
                else:
                    rg.finish(check=True, timeout=5, context="Workspace search")
        except Exception as error:
            detail = str(error)
            if "regex parse error" in detail.lower():
                detail = f"搜索表达式无效: {detail}"
            return {
                "root": root,
                "query": query,
                "files": [],
                "total": 0,
                "truncated": False,
                "error": f"工作区搜索失败: {detail}",
                "durationMs": round((time.monotonic() - started) * 1000),
            }
        return {
            "root": root,
            "query": query,
            "files": list(files.values()),
            "total": total,
            "truncated": truncated,
            "durationMs": round((time.monotonic() - started) * 1000),
        }

    def export_visible_content(
        self, file_id: str, format: str = "txt", include_line_numbers: bool = True
    ) -> dict:
        """内存渲染当前可见行，供前端浏览器下载。"""
        from loglayer.export import LogExporter

        session = self._sessions.get(file_id)
        if session is None:
            return {"error": "文件未打开"}
        exporter = LogExporter(file_id, session.source_path)
        return exporter.render_visible_content(self, format, include_line_numbers)

    def collect_visible_line_data(
        self, file_id: str, max_lines: int = 100000
    ) -> tuple[list[dict], bool, Optional[str]]:
        """导出一致快照：锁内读取，并在前后校验 watch baseline。

        返回 (lines, truncated, error)。error 为 ``file_view_unavailable`` 时，
        调用方不得输出任何行，避免把新旧文件内容混在一起。
        """
        session = self._sessions.get(file_id)
        if session is None:
            return [], False, "file_not_found"

        with session.read_lock:
            if session.closed:
                return [], False, "file_not_found"

            reader = session.watch_reader
            try:
                if reader is not None:
                    reader.validate(session.watch_baseline)

                view = LineContentView(session)
                lines = []
                for physical_idx, visual_idx, content in view.iter_visible(max_lines):
                    item = {"index": physical_idx, "content": content}
                    if visual_idx is not None:
                        item["visual_index"] = visual_idx
                    lines.append(item)

                visible = session.visible_indices
                total = len(visible) if visible is not None else len(session.line_offsets)
                truncated = total > max_lines

                if reader is not None:
                    reader.validate(session.watch_baseline)
                return lines, truncated, None
            except OSError:
                return [], False, "file_view_unavailable"

    def reload_plugins(self) -> bool:
        return self._registry.reload_plugins()

    def get_encoding_options(self) -> str:
        return json.dumps(list_encoding_options(), ensure_ascii=False)

    def set_file_encoding(self, file_id: str, encoding: str = "auto") -> bool:
        """兼容旧调用方的布尔入口；结构化失败细节由 set_file_encoding_detailed 提供。"""
        return bool(self.set_file_encoding_detailed(file_id, encoding).get("ok"))

    def set_file_encoding_detailed(
        self, file_id: str, encoding: str = "auto"
    ) -> dict:
        """完整严格校验通过后才切换编码；失败时保留原编码与原会话数据。"""
        session = self._sessions.get(file_id)
        if session is None:
            return {"ok": False, "code": "session_not_found", "status": "not_found"}
        if session.closed:
            return {"ok": False, "code": "session_closed", "status": "not_found"}
        requested = None if encoding in (None, "", "auto") else encoding
        # 校验不持有会话读锁/桥接锁，慢校验不阻塞其他读取。
        try:
            inspection = inspect_log_file(session.path, requested)
        except ValueError:
            return {"ok": False, "code": "invalid_encoding", "status": "invalid_encoding"}
        except Exception as error:
            print(f"[Bridge] Encoding switch error: {error}")
            return {"ok": False, "code": "encoding_check_failed", "status": "error"}
        if inspection.get("status") != "valid":
            return {
                "ok": False,
                "code": {
                    "invalid_text": "invalid_text_file",
                    "encoding_mismatch": "encoding_mismatch",
                    "binary": "binary_file",
                }.get(inspection.get("status"), "invalid_log_file"),
                "status": inspection.get("status"),
                "inspection": inspection,
            }

        with session.read_lock:
            if session.closed or self._sessions.get(file_id) is not session:
                return {"ok": False, "code": "session_closed", "status": "not_found"}
            old_encoding = session.encoding
            session.encoding = inspection["encoding"]
            session.encoding_source = inspection.get("encodingSource") or (
                "user" if requested is not None else "detected"
            )
            session.encoding_override = requested is not None
            session.time_index_cache.clear()
            session.processing_cache.clear()
            session.rendering_cache.clear()
            encoding_changed = session.encoding != old_encoding

            if encoding_changed:
                session.line_offsets = self._scan_session_offsets(session)
                session.visible_indices = None
                session.base_visible_indices = None
                session.search_matches = None
                session.watch_analysis_version = -1
                if self._cache is not None:
                    self._cache.invalidate(session.path)
                self.invalidate_stats(session.path)

            self._update_json_metadata(session)
            source_path = session.source_path
            name = (
                session.provider.get_name(source_path)
                if session.provider
                else Path(source_path).name
            )
            self.fileLoaded.emit(
                file_id,
                json.dumps(
                    {
                        "name": name,
                        "size": session.size,
                        "lineCount": len(session.line_offsets),
                        "path": source_path,
                        **self._file_metadata_fields(session),
                    }
                ),
            )
            if encoding_changed:
                self._start_pipeline(file_id, session.layer_instances)
            return {
                "ok": True,
                "fileId": file_id,
                "encoding": session.encoding,
                "encodingSource": session.encoding_source,
            }

    def _apply_search_filter(self, session):
        """按搜索过滤模式收敛最终可见行集（fix-search-mode-parity D1）。

        `base_visible_indices` 只含图层过滤结果；过滤模式再与搜索匹配求交，
        其他模式直接回落 base。返回最终可见行集（None = 全可见）。
        """
        base = session.base_visible_indices
        config = session.search_config or {}
        matches = session.search_matches
        if config.get("mode") == "filter" and config.get("query") and matches is not None:
            visible = intersect_sorted_indices(base, matches)
            # 过滤模式：匹配集同步收敛到可见集，保证计数/导航与可见行一致
            session.search_matches = visible
            session.visible_indices = visible
        else:
            session.visible_indices = base
        return session.visible_indices

    def _on_pipeline_finished(self, file_id, visible_indices, search_matches):
        if file_id not in self._sessions:
            return
        session = self._sessions[file_id]
        with session.read_lock:
            if session.closed or session.watch_reader is not None:
                return
            self._commit_pipeline_result(session, visible_indices, search_matches)

    def _commit_pipeline_result(self, session, visible_indices, search_matches):
        file_id = session.id
        session.base_visible_indices = visible_indices
        session.search_matches = search_matches
        session.processing_cache.clear()
        session.rendering_cache.clear()
        with self._workspace_lock:
            # 过滤结果写回缓存（仅真实管线计算后；缓存命中路径跳过，避免污染统计）
            if session.layers_hash and not session._pipeline_from_cache:
                cache_store = self._get_cache_store()
                if cache_store is not None:
                    cache_store.put_pipeline(
                        session.path,
                        session.layers_hash,
                        session.base_visible_indices,
                        file_hash=getattr(session, "pipeline_file_hash", None),
                    )
            # 搜索匹配写回缓存（仅真实计算路径；搜索缓存命中路径跳过）
            if session.query_hash and not session._search_from_cache:
                cache_store = self._get_cache_store()
                if cache_store is not None and search_matches is not None:
                    cache_store.put_search(
                        session.path,
                        session.query_hash,
                        search_matches,
                        file_hash=getattr(session, "pipeline_file_hash", None),
                    )
        self._apply_search_filter(session)
        indices_len = (
            len(session.visible_indices)
            if session.visible_indices is not None
            else len(session.line_offsets)
        )
        matches_len = (
            len(session.search_matches) if session.search_matches is not None else 0
        )
        self.pipelineFinished.emit(file_id, indices_len, matches_len)
        self.operationStatusChanged.emit(file_id, "ready", 100)
        timing(
            "pipeline.finished", file_id, getattr(session, "pipeline_t0", None),
            f"indices={indices_len} matches={matches_len}",
        )

    # Search methods have been moved to SearchMixin

    def check_file_watch(self, file_id: str) -> dict:
        session = self._sessions.get(file_id)
        if session is None:
            return {"error": "File not open"}
        with session.read_lock:
            if session.closed or self._sessions.get(file_id) is not session:
                return {"error": "File not open"}
            if getattr(session, "compressed", False):
                return {**session.watch_status, "state": "unavailable"}
            indexer = session.workers.get("indexing")
            if indexer and indexer.isRunning():
                return {**session.watch_status, "state": "updating"}
            if session.watch_task is None or session.watch_task.done():
                previous = session.watch_status
                if session.watch_task is None:
                    previous = {**previous, "state": "updating"}
                session.watch_task = self.executor.submit(self._refresh_watched_file, session)
                return dict(previous)
            return {**session.watch_status, "state": "updating"}

    def _refresh_watched_file(self, session) -> None:
        candidate = None
        try:
            with session.read_lock:
                if session.closed or self._sessions.get(session.id) is not session:
                    return
                baseline = session.watch_baseline
                layers, search = session.layer_instances, session.search_config
                session_encoding = session.encoding
                encoding_source = session.encoding_source
                encoding_override = session.encoding_override
                analysis_version = session.analysis_version
                analysis_changed = session.watch_analysis_version != analysis_version
                layer_configs = json.loads(json.dumps(session.layers))
                old_line_count = len(session.line_offsets)
                old_visible = session.base_visible_indices
                old_matches = session.search_matches
                session.watch_dirty = False
            candidate_kwargs = {
                "encoding": session_encoding,
                "encoding_source": encoding_source,
                "allow_redetect": not encoding_override,
            }
            try:
                signature = inspect.signature(build_watch_candidate)
                has_var_kw = any(
                    param.kind == inspect.Parameter.VAR_KEYWORD
                    for param in signature.parameters.values()
                )
                if not has_var_kw:
                    candidate_kwargs = {
                        key: value
                        for key, value in candidate_kwargs.items()
                        if key in signature.parameters
                    }
            except (TypeError, ValueError):
                pass
            candidate = build_watch_candidate(
                session.path, baseline, **candidate_kwargs
            )
            analysis_encoding = candidate.encoding
            visible = matches = None
            has_search = bool((search or {}).get("query"))
            fast_append = (
                candidate.change == "append"
                and not analysis_changed
                and not candidate.delta.touched_last_line
                and baseline is not None
            )
            if fast_append and layers and old_visible is None:
                fast_append = False
            if fast_append and has_search and old_matches is None:
                fast_append = False
            # 依赖最新时间戳的图层在追加后旧行窗口边界会变化，必须全量重算。
            if fast_append and any(
                getattr(layer, "requires_full_recompute_on_append", False)
                for layer in layers
            ):
                fast_append = False
            if candidate.change in ("replace", "rewrite", "truncate") or (
                candidate.change == "append" and candidate.delta.touched_last_line
            ):
                # 分析前失效时间索引/最新时间戳缓存，避免快照末尾行变化命中陈旧值。
                session.time_index_cache.clear()

            if (candidate.change != "unchanged" or analysis_changed) and (
                layers or has_search
            ):
                # Create separate layer instances: pipeline reset/process may mutate them.
                with session.read_lock:
                    analysis_layers = []
                    for config in effectively_enabled_layer_configs(layer_configs):
                        if self._registry.is_rendering_layer(config["type"]):
                            continue
                        layer = self._registry.create_layer_instance(config["type"], config["config"])
                        if layer is not None:
                            analysis_layers.append(layer)
                if fast_append:
                    # 只分析 [旧 EOF, 新 EOF)；line_base 把分片行号平移为全局
                    start_offset = baseline.size
                    new_visible = None
                    new_matches = None
                    bounded = BoundedInput(
                        candidate.handle,
                        candidate.snapshot.size,
                        start=start_offset,
                    )
                    if analysis_layers:
                        worker = PipelineWorker(
                            self._rg_path,
                            session.path,
                            analysis_layers,
                            search,
                            bounded_input=bounded,
                            line_base=old_line_count,
                            encoding=analysis_encoding,
                        )
                        new_visible, new_matches = worker.run_sync()
                    elif has_search:
                        new_matches = compute_search_matches(
                            self._rg_path,
                            session.path,
                            search,
                            bounded_input=bounded,
                            line_base=old_line_count,
                            encoding=analysis_encoding,
                        )
                    if analysis_layers and new_visible is not None:
                        visible = array.array("I", old_visible)
                        visible.extend(new_visible)
                    elif not analysis_layers:
                        visible = None
                    else:
                        # 处理层存在但本次没有新增可见行：保留旧可见集
                        visible = array.array("I", old_visible)
                    if has_search:
                        matches = array.array("I", old_matches)
                        if new_matches:
                            matches.extend(new_matches)
                    else:
                        matches = None
                else:
                    bounded = BoundedInput(candidate.handle, candidate.snapshot.size)
                    if candidate.change == "append":
                        analysis_offsets = array.array("Q", session.line_offsets)
                        analysis_offsets.extend(candidate.delta.offsets)
                    elif candidate.change == "unchanged":
                        analysis_offsets = session.line_offsets
                    else:
                        analysis_offsets = candidate.delta.offsets
                    reader_mmap = None
                    line_reader = None
                    if analysis_offsets and candidate.snapshot.size > 0:
                        # 独立 mmap 供时间预过滤读取同一快照；不干扰 BoundedInput 的句柄
                        reader_mmap = mmap.mmap(
                            candidate.handle.fileno(),
                            candidate.snapshot.size,
                            access=mmap.ACCESS_READ,
                        )
                        line_reader = LineReader(
                            analysis_offsets,
                            candidate.snapshot.size,
                            mmap_obj=reader_mmap,
                            encoding=analysis_encoding,
                        )
                    try:
                        worker = PipelineWorker(
                            self._rg_path,
                            session.path,
                            analysis_layers,
                            search,
                            bounded_input=bounded,
                            line_reader=line_reader,
                            time_index_cache=session.time_index_cache,
                            encoding=analysis_encoding,
                        )
                        visible, matches = worker.run_sync()
                    finally:
                        if reader_mmap is not None:
                            reader_mmap.close()
            with session.read_lock:
                if session.closed or self._sessions.get(session.id) is not session:
                    return
                candidate.validate(session.path)
                if analysis_version != session.analysis_version:
                    session.watch_dirty = True
                    return
                if (
                    candidate.change == "append"
                    and baseline is not None
                    and not candidate.delta.touched_last_line
                ):
                    self.update_log_level_stats_append(
                        session.path,
                        baseline.size,
                        candidate.snapshot.size,
                        candidate.handle,
                        encoding=analysis_encoding,
                    )
                if not session.use_watch_reader():
                    raise OSError("File reader is not ready")
                for name in ("pipeline", "stats"):
                    self._retire_worker(session.workers.pop(name, None))
                snapshot = candidate.snapshot
                change = candidate.change
                new_lines = candidate.delta.new_lines if change == "append" else 0
                encoding_changed = candidate.encoding != session.encoding
                if change != "unchanged" or analysis_changed:
                    if change == "append":
                        session.line_offsets.extend(candidate.delta.offsets)
                    elif change != "unchanged":
                        session.line_offsets = candidate.delta.offsets
                    # 纯尾部追加/配置重算可复用旧块；重写/截断/补完旧最后一行则失效
                    if change in ("replace", "rewrite", "truncate") or (
                        change == "append" and candidate.delta.touched_last_line
                    ):
                        session.time_index_cache.clear()
                    if change != "unchanged":
                        session.encoding = candidate.encoding
                        session.encoding_source = candidate.encoding_source
                        if encoding_changed:
                            session.time_index_cache.clear()
                    old_handle = session.file_obj
                    session.file_obj = candidate.handle
                    session.watch_reader = WatchReader(candidate.handle)
                    candidate = None
                    old_handle.close()
                    session.size = snapshot.size
                    session.watch_baseline = snapshot
                    session.base_visible_indices = visible
                    session.search_matches = matches
                    self._apply_search_filter(session)
                    session.watch_analysis_version = analysis_version
                    session.processing_cache.clear()
                    session.rendering_cache.clear()
                    if change in ("replace", "rewrite", "truncate") or encoding_changed:
                        if change in ("replace", "rewrite", "truncate"):
                            self._invalidate_bookmarks_for_replaced_file(session)
                        self.invalidate_stats(session.path)
                    if self._cache is not None and (
                        encoding_changed or change in ("replace", "rewrite", "truncate")
                    ):
                        self._cache.invalidate(session.path)
                    metadata_changed = False
                    if change in ("replace", "rewrite", "truncate") or encoding_changed:
                        metadata_changed = self._update_json_metadata(session)
                    if encoding_changed or metadata_changed:
                        name = (
                            session.provider.get_name(session.path)
                            if session.provider
                            else Path(session.path).name
                        )
                        self.fileLoaded.emit(
                            session.id,
                            json.dumps(
                                {
                                    "name": name,
                                    "size": session.size,
                                    "lineCount": len(session.line_offsets),
                                    "path": session.path,
                                    **self._file_metadata_fields(session),
                                }
                            ),
                        )
                self._publish_watch_status(session, snapshot, change, new_lines, analysis_changed)
        except Exception as error:
            with session.read_lock:
                if not session.closed and self._sessions.get(session.id) is session:
                    session.watch_status = {
                        **session.watch_status, "state": "unavailable", "message": str(error),
                        "sequence": session.watch_status["sequence"] + 1,
                    }
                    self.fileWatchUpdated.emit(dict(session.watch_status))
        finally:
            if candidate is not None:
                candidate.handle.close()
            with session.read_lock:
                if session.watch_dirty and not session.closed and self._sessions.get(session.id) is session:
                    session.watch_task = self.executor.submit(self._refresh_watched_file, session)

    def _publish_watch_status(self, session, snapshot, change, new_lines=0, analysis_changed=False) -> None:
        status = session.watch_status
        reset = change not in ("append", "unchanged")
        session.watch_status = {
            **status, "state": "ready", "message": "",
            "change": status["change"] if change == "unchanged" else change,
            "revision": status["revision"] + (change != "unchanged" or analysis_changed),
            "sequence": status["sequence"] + 1,
            "generation": status["generation"] + reset,
            "appendedTotal": 0 if reset else status["appendedTotal"] + new_lines,
            "rawLineCount": len(session.line_offsets),
            "lineCount": len(session.line_offsets) if session.visible_indices is None else len(session.visible_indices),
            "size": snapshot.size,
            "matchCount": 0 if session.search_matches is None else len(session.search_matches),
        }
        self.fileWatchUpdated.emit(dict(session.watch_status))

    def _invalidate_bookmarks_for_replaced_file(self, session) -> None:
        layer = self._get_bookmark_layer(session)
        if layer is None or not layer.bookmarks:
            return
        with self._workspace_lock:
            _, store = self._session_and_store(session.id)
            if store is not None:
                key = self._to_stored_path(str(store.root), session.source_path)
                archive_key = f"bookmarks.invalidated.{key}.{session.instance_id}.{session.watch_status['generation']}"
                try:
                    store.put(archive_key, json.dumps(layer.bookmarks))
                except Exception as error:
                    print(f"[Bookmark] Archive error: {error}")
        layer.clear_all()
        for config in session.layers:
            if config.get("id") == layer.id:
                config.setdefault("config", {})["bookmarks"] = {}
        self._persist_bookmarks(session.id)

    def read_processed_lines(
        self, file_id: str, start_line: int, count: int, *,
        session_id: str | None = None, revision: int | None = None,
    ) -> str:
        return self._read_session_view(
            file_id, self._read_processed_lines, start_line, count,
            session_id=session_id, revision=revision,
        )

    def _read_session_view(self, file_id, read, *args, session_id=None, revision=None) -> str:
        session = self._sessions.get(file_id)
        if session is None:
            return "[]"
        with session.read_lock:
            if session.closed:
                return "[]"
            if (session_id is not None and session.instance_id != session_id) or (
                revision is not None and session.watch_status["revision"] != revision
            ):
                return json.dumps({"error": "stale_file_view"})
            reader = session.watch_reader
            try:
                if reader is not None:
                    reader.validate(session.watch_baseline)
                result = read(session, *args)
                if reader is not None:
                    reader.validate(session.watch_baseline)
                return result
            except OSError:
                # 本次请求可能已填入部分渲染缓存，不能让它成为下次结果。
                session.rendering_cache.clear()
                return json.dumps({"error": "file_view_unavailable"})

    def _read_processed_lines(self, session, start_line: int, count: int) -> str:
        file_id = session.id
        t0 = timing_start()
        # LOGLAYER_DEBUG 门控：关闭时零开销（不拼接字符串）
        _debug = os.environ.get("LOGLAYER_DEBUG") == "1"
        try:
            if session.watch_reader is None and (
                session.mmap is None or getattr(session.mmap, "closed", False)
            ):
                if _debug:
                    mmap_state = "None" if session.mmap is None else "closed"
                    print(f"[Read] fileId={file_id} range=[{start_line},{start_line+count}) total=0 mmap={mmap_state} v_indices=None cacheHit=0 skipped=0")
                return "[]"
            if start_line < 0:
                if _debug:
                    print(f"[Read] fileId={file_id} range=[{start_line},{start_line+count}) total=0 mmap=ok v_indices=None cacheHit=0 skipped=0")
                return "[]"
            v_indices = session.visible_indices
            offsets = session.line_offsets
            total = len(v_indices) if v_indices is not None else len(offsets)
            end_idx = min(start_line + count, total)
            # 定长语义：结果长度 == end_idx - start_line，无法提供的位置以 null 占位
            expected = end_idx - start_line
            if expected <= 0:
                if _debug:
                    print(f"[Read] fileId={file_id} range=[{start_line},{end_idx}) total={total} mmap=ok v_indices={len(v_indices) if v_indices is not None else None} cacheHit=0 skipped=0")
                return "[]"
            results: list = [None] * expected  # type: ignore
            skipped = 0
            cache_hit = 0
            view = LineContentView(session)
            for idx, i in enumerate(range(start_line, end_idx)):
                if i in session.rendering_cache:
                    results[idx] = session.rendering_cache[i]
                    cache_hit += 1
                    continue
                try:
                    line_data = view.read_visible(i)
                except (IndexError, ValueError):
                    line_data = None
                if line_data is None:
                    skipped += 1
                    results[idx] = None
                    continue
                results[idx] = line_data
            if _debug:
                print(f"[Read] fileId={file_id} range=[{start_line},{end_idx}) total={total} mmap=ok v_indices={len(v_indices) if v_indices is not None else None} cacheHit={cache_hit} skipped={skipped} rows={len(results)}")
            timing("read_lines", file_id, t0, f"rows={len(results)} skipped={skipped}")
            return json.dumps(results)
        except (ValueError, RuntimeError) as e:
            print(f"[Bridge] Session error for {file_id}: {e}")
            return "[]"

    def list_directory(self, folder_path: str) -> str:
        return json.dumps(get_directory_contents(folder_path))

    def save_workspace_config(self, folder_path: str, config_json: str) -> bool:
        """兼容壳：解析旧 config JSON，转写入统一工作区存储（files 表 + activeFilePath）。

        前端 `useWorkspaceConfig` 仍调用本方法保存文件历史；新底座接管存储，
        `config.json` 不再作为写入目标。写入前将 files[] 与 activeFilePath
        转为相对工作区根的存储形式（工作区外/跨盘条目兜底存绝对路径）。
        """
        try:
            with self._workspace_lock:
                store = self._current_workspace_store(folder_path)
                if store is None:
                    return False
                config = json.loads(config_json)
                files = config.get("files") or []
                if files:
                    stored_files = []
                    for entry in files:
                        stored = dict(entry)
                        stored["path"] = self._to_stored_path(
                            folder_path, stored.get("path") or ""
                        )
                        stored_files.append(stored)
                    store.set_files(stored_files)
                active = config.get("activeFilePath") or ""
                store.put(
                    "activeFilePath",
                    self._to_stored_path(folder_path, active) if active else "",
                )
                return True
        except Exception as e:
            print(f"[Workspace] Error saving config: {e}")
            return False

    def load_workspace_config(self, folder_path: str) -> str:
        """兼容壳：从统一工作区存储读取文件历史，重建旧 config JSON 格式返回。

        `WorkspaceConfig.files[]` 的 schema 与读写由统一底座接管。
        """
        try:
            with self._workspace_lock:
                store = self._current_workspace_store(folder_path)
                if store is None:
                    return ""
                files = store.get_files()
                if not files:
                    return ""
                active = store.get("activeFilePath") or ""
                config = {
                    "version": 2,
                    "lastModified": time.strftime("%Y-%m-%dT%H:%M:%S"),
                    "files": files,
                    "activeFilePath": active or None,
                }
                return json.dumps(config, ensure_ascii=False)
        except Exception as e:
            print(f"[Workspace] Error loading config: {e}")
            return ""

    def get_search_results_page(self, file_id: str, start_rank: int, count: int) -> str:
        """搜索分页预览：一次返回一页 rank 的可视索引、内容与过滤可见性。

        只读取匹配行本身，不按首尾行号读取整段，避免稀疏匹配放大响应体。
        """
        session = self._sessions.get(file_id)
        if session is None:
            return "[]"
        try:
            start = max(0, int(start_rank))
            limit = max(1, min(int(count), 200))
        except (TypeError, ValueError):
            start, limit = 0, 50
        with session.read_lock:
            matches = session.search_matches
            if matches is None:
                return "[]"
            end = min(len(matches), start + limit)
            visible = session.visible_indices
            view = LineContentView(session)
            rows = []
            for rank in range(start, end):
                physical = int(matches[rank])
                if visible is None:
                    visual = physical
                    hidden = False
                else:
                    pos = bisect.bisect_left(visible, physical)
                    if pos < len(visible) and int(visible[pos]) == physical:
                        visual = pos
                        hidden = False
                    else:
                        visual = -1
                        hidden = True
                content = ""
                try:
                    if not hidden:
                        line_data = view.read_visible(visual)
                        if line_data:
                            content = str(line_data.get("content", ""))
                    else:
                        raw = view.read_physical(physical, strip=True)
                        if raw is not None:
                            content = raw
                except Exception:
                    content = ""
                rows.append(
                    {
                        "rank": rank,
                        "visualIndex": visual,
                        "content": content,
                        "hidden": hidden,
                    }
                )
            return json.dumps(rows, ensure_ascii=False)

    def get_lines_by_indices(self, file_id: str, indices: list) -> str:
        """获取指定索引的行内容（纯文本）"""
        return self._read_session_view(file_id, self._get_lines_by_indices, indices)

    def _get_lines_by_indices(self, session, indices: list) -> str:
        try:
            if session.mmap is None and session.watch_reader is None:
                return "[]"
            view = LineContentView(session)
            results = []

            for idx in indices[:100]:  # 限制最多100行
                content = view.read_physical(
                    idx, max_bytes=200, strip_newlines=True, mark_truncated=False
                )
                if content is None:
                    continue
                results.append({"index": idx, "text": content})
            return json.dumps(results)
        except (ValueError, RuntimeError) as e:
            print(f"[Bridge] get_lines_by_indices error for {session.id}: {e}")
            return "[]"

    def ready(self):
        self.frontendReady.emit()

    def search_ripgrep(
        self,
        file_id: str,
        query: str,
        regex: bool = False,
        case_sensitive: bool = False,
        whole_word: bool = False,
        mode: str = "highlight",
    ) -> bool:
        session = self._sessions.get(file_id)
        if session is None:
            return False
        with session.read_lock:
            if not query:
                session.search_config = None
            else:
                session.search_config = {
                    "query": query,
                    "regex": regex,
                    "caseSensitive": case_sensitive,
                    "wholeWord": whole_word,
                    "mode": mode,
                }
            self._start_pipeline(file_id, session.layer_instances)
        return True

    def _session_lock_for(self, file_id: str) -> threading.RLock:
        with self._session_locks_guard:
            lock = self._session_locks.get(file_id)
            if lock is None:
                lock = threading.RLock()
                self._session_locks[file_id] = lock
            return lock

    def _register_session(self, file_id: str, session) -> None:
        """原子安装新会话并关闭被替换的旧会话，避免并发打开泄漏/半初始化。"""
        with self._session_lock_for(file_id):
            previous = self._sessions.get(file_id)
            self._sessions[file_id] = session
        if previous is not None and previous is not session:
            previous.close(self)

    def close_file(self, file_id: str):
        with self._session_lock_for(file_id):
            session = self._sessions.pop(file_id, None)
        if session is not None:
            session.close(self)

    def select_files(self) -> str:
        # 桌面壳插槽：注入对象需实现 create_file_dialog(kind, allow_multiple, file_types)
        # kind 约定：0=OPEN（多选文件）、1=FOLDER（pywebview FileDialog 数值语义）
        if hasattr(self, "window"):
            paths = self.window.create_file_dialog(
                0,
                allow_multiple=True,
                file_types=("Log files (*.log;*.txt;*.json)", "All files (*.*)"),
            )
            return json.dumps(paths if paths else [])

        # Fallback to tkinter for browser-only mode
        if tk and filedialog:
            root = tk.Tk()
            root.withdraw()
            root.attributes("-topmost", True)
            paths = filedialog.askopenfilenames(
                title="选择日志文件",
                filetypes=[("Log files", "*.log *.txt *.json"), ("All files", "*.*")],
            )
            root.destroy()
            return json.dumps(list(paths) if paths else [])

        return "[]"

    def select_folder(self) -> str:
        if hasattr(self, "window"):
            path = self.window.create_file_dialog(1)
            return path[0] if path else ""

        # Fallback to tkinter for browser-only mode
        if tk and filedialog:
            root = tk.Tk()
            root.withdraw()
            root.attributes("-topmost", True)
            path = filedialog.askdirectory(title="选择项目文件夹")
            root.destroy()
            return path if path else ""

        return ""

    def list_logs_in_folder(self, folder_path: str) -> str:
        from .utils import get_log_files_recursive

        return json.dumps(get_log_files_recursive(folder_path))

    # SearchMixin provides:
    # get_search_match_index, get_nearest_search_rank, get_search_matches_range,
    # toggle_bookmark, get_bookmarks, get_nearest_bookmark_index, clear_bookmarks,
    # physical_to_visual_index, update_bookmark_comment

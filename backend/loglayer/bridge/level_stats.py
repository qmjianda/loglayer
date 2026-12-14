"""文件级日志级别统计：rg 扫描、缓存、并发去重、追加合并与失效。"""

import inspect
import os
import re
import subprocess
import threading
from typing import Callable

from loglayer.encoding import decode_bytes, rg_encoding_for
from loglayer.rg_command import build_command

from .rg_process import RgProcess
from .utils import timing

# 文件级级别统计的级别集合与优先级（log-level-stats D1/D2）
LOG_LEVELS = ["ERROR", "WARN", "INFO", "DEBUG", "TRACE", "FATAL"]
LOG_LEVEL_PRIORITY = {
    "FATAL": 0,
    "ERROR": 1,
    "WARN": 2,
    "INFO": 3,
    "DEBUG": 4,
    "TRACE": 5,
}
STATS_CACHE_LIMIT_DEFAULT = 64


def scan_log_level_stats(
    rg_path: str, file_path: str, encoding: str = "utf-8"
) -> dict:
    """单次 rg 扫描，按行归并级别（一行只计最高优先级）。

    使用 Popen 流式读取：rg 对 1.3GB 文件可能输出上千万行匹配，
    capture_output 会把全部输出留在内存，峰值可达 GB 级。
    """
    results = {level: 0 for level in LOG_LEVELS}
    try:
        pattern = "\\b(" + "|".join(LOG_LEVELS) + ")\\b"
        cmd = build_command(
            rg_path,
            pattern,
            regex=True,
            case_sensitive=False,
            only_matching=True,
            line_number=True,
            target=file_path,
            encoding=rg_encoding_for(encoding),
        )
        with RgProcess(
            cmd,
            stderr=subprocess.PIPE,
            text=True,
            encoding="utf-8",
            errors="replace",
        ) as rg:
            current_line = -1
            best_rank = -1
            best_level = None
            assert rg.stdout is not None
            for raw_line in rg.stdout:
                line_no_str, sep, token = raw_line.partition(":")
                if not sep:
                    continue
                try:
                    line_no = int(line_no_str)
                except ValueError:
                    continue
                level = token.strip().upper()
                rank = LOG_LEVEL_PRIORITY.get(level)
                if rank is None:
                    continue
                if line_no != current_line:
                    if best_level is not None:
                        results[best_level] += 1
                    current_line = line_no
                    best_rank = rank
                    best_level = level
                elif rank < best_rank:
                    best_rank = rank
                    best_level = level
            if best_level is not None:
                results[best_level] += 1
            returncode = rg.finish(check=False, timeout=30, context="LogLevelStats")
            if returncode not in (0, 1):
                stderr = rg.last_stderr or ""
                if isinstance(stderr, bytes):
                    stderr = stderr.decode("utf-8", errors="replace")
                print(f"[LogLevelStats] rg failed ({returncode}): {stderr.strip()}")
    except Exception as error:
        print(f"[LogLevelStats] Error: {error}")
    for level in LOG_LEVELS:
        timing(f"stats.level.{level}", "", None, f"count={results[level]}")
    return results


class LevelStatsService:
    """文件级统计缓存：LRU、并发去重、追加合并、失效代际与诊断计数。"""

    def __init__(
        self,
        scan: Callable[[str], dict],
        cache_limit: int = STATS_CACHE_LIMIT_DEFAULT,
    ) -> None:
        self._scan = scan
        self._cache_limit = cache_limit
        self._cache: dict = {}
        self._latest: dict = {}
        self._inflight: dict = {}
        self._lock = threading.Lock()
        self._hits = 0
        self._misses = 0
        self._generation = 0

    @property
    def cache(self) -> dict:
        return self._cache

    @property
    def cache_limit(self) -> int:
        return self._cache_limit

    @cache_limit.setter
    def cache_limit(self, value: int) -> None:
        self._cache_limit = value

    def _scan_with_encoding(self, file_path: str, encoding: str) -> dict:
        scan = self._scan
        try:
            inspect.signature(scan).bind(file_path, encoding)
        except (TypeError, ValueError):
            return scan(file_path)
        return scan(file_path, encoding)

    def get(self, file_path: str, encoding: str = "utf-8") -> dict:
        """计算文件统计；同一键并发请求只执行一次扫描。"""
        zero_stats = {level: 0 for level in LOG_LEVELS}
        key = self._cache_key(file_path, encoding)
        if key is None:
            return self._scan_with_encoding(file_path, encoding)

        event = None
        with self._lock:
            cached = self._cache.pop(key, None)
            if cached is not None:
                self._cache[key] = cached  # 命中后移到末尾（LRU）
                self._hits += 1
                self._latest[(key[0], key[3])] = (key[1], dict(cached))
                return dict(cached)

            inflight = self._inflight.get(key)
            if inflight is None:
                event = threading.Event()
                self._inflight[key] = event
                self._misses += 1
                generation = self._generation
                is_leader = True
            else:
                is_leader = False

        if not is_leader:
            # 等待执行者完成；若期间被 invalidate/clear，事件会被提前 set
            inflight.wait(timeout=35)
            with self._lock:
                cached = self._cache.get(key)
                if cached is not None:
                    self._hits += 1
                    self._latest[(key[0], key[3])] = (key[1], dict(cached))
                    return dict(cached)
            return zero_stats

        try:
            stats = self._scan_with_encoding(file_path, encoding)
            with self._lock:
                # 扫描期间发生失效（文件变化/清空）则不写回，避免保存过期结果
                if self._generation == generation:
                    self._cache[key] = stats
                    self._trim_cache_locked()
            self._remember_latest(file_path, stats, size=key[1], encoding=encoding)
            return dict(stats)
        finally:
            with self._lock:
                if self._inflight.get(key) is event:
                    self._inflight.pop(key, None)
            if event is not None:
                event.set()

    def append(
        self,
        file_path: str,
        old_size: int,
        new_size: int,
        handle,
        encoding: str = "utf-8",
    ) -> bool:
        """基于已发布统计合并 [old_size, new_size) 新增行的级别计数。

        返回 False 表示没有可用的旧统计或范围无效，调用方保持旧缓存，
        后续 get 会回退全量计算。
        """
        if new_size <= old_size:
            return False
        try:
            real_path = os.path.realpath(file_path)
        except OSError:
            return False
        latest_key = (real_path, encoding)
        with self._lock:
            entry = self._latest.get(latest_key)
            if entry is None or entry[0] != old_size:
                return False
            base = entry[1]
        try:
            handle.seek(old_size)
            chunk = handle.read(new_size - old_size)
        except Exception:
            return False
        if len(chunk) != new_size - old_size:
            return False
        stats = dict(base)
        for raw_line in decode_bytes(chunk, encoding, "replace").splitlines():
            best_rank = None
            best_level = None
            for match in re.finditer(
                r"\b(" + "|".join(LOG_LEVELS) + r")\b", raw_line, re.IGNORECASE
            ):
                level = match.group(1).upper()
                rank = LOG_LEVEL_PRIORITY.get(level)
                if rank is None:
                    continue
                if best_rank is None or rank < best_rank:
                    best_rank = rank
                    best_level = level
            if best_level is not None:
                stats[best_level] += 1
        # 只有当前文件仍是本次已提交大小时才写缓存，避免把旧统计写到新键。
        try:
            info = os.stat(real_path)
        except OSError:
            return False
        if info.st_size != new_size:
            return False
        with self._lock:
            self._latest[latest_key] = (new_size, dict(stats))
            self._cache[(real_path, new_size, info.st_mtime_ns, encoding)] = dict(stats)
            self._trim_cache_locked()
        return True

    def invalidate(self, file_path: str) -> None:
        """失效指定文件的统计缓存（供 live-tail 追加/截断后调用）。"""
        if not file_path:
            return
        real_path = os.path.realpath(file_path)
        with self._lock:
            self._generation += 1
            for key in [k for k in self._latest if k[0] == real_path]:
                self._latest.pop(key, None)
            for key in [k for k in self._cache if k[0] == real_path]:
                self._cache.pop(key, None)
            for key, event in list(self._inflight.items()):
                if key[0] == real_path:
                    self._inflight.pop(key, None)
                    event.set()

    def clear(self) -> None:
        """清空统计缓存与在途记录（供 /api/cache/clear 调用）。"""
        with self._lock:
            self._generation += 1
            self._cache.clear()
            for event in self._inflight.values():
                event.set()
            self._inflight.clear()

    def snapshot(self) -> dict:
        """诊断快照：命中/未命中/当前条目数。"""
        with self._lock:
            return {
                "hit": self._hits,
                "miss": self._misses,
                "entries": len(self._cache),
            }

    @staticmethod
    def _cache_key(file_path: str, encoding: str = "utf-8"):
        """统计缓存键：真实路径 + 大小 + mtime + 编码（log-level-stats D3）。"""
        try:
            real_path = os.path.realpath(file_path)
            file_stat = os.stat(real_path)
            return (real_path, file_stat.st_size, file_stat.st_mtime_ns, encoding)
        except OSError:
            return None

    def _remember_latest(
        self,
        file_path: str,
        stats: dict,
        size: int | None = None,
        encoding: str = "utf-8",
    ) -> None:
        """记录最近一次已发布统计及其对应文件大小，供追加增量合并。"""
        try:
            real_path = os.path.realpath(file_path)
            if size is None:
                size = os.stat(real_path).st_size
        except OSError:
            return
        with self._lock:
            self._latest[(real_path, encoding)] = (size, dict(stats))

    def _trim_cache_locked(self) -> None:
        """按最近使用淘汰，缓存容量有界（调用方需持有锁）。"""
        while len(self._cache) > self._cache_limit:
            oldest_key = next(iter(self._cache))
            if oldest_key == next(reversed(self._cache)):
                # 至少保留当前条目
                break
            self._cache.pop(oldest_key, None)

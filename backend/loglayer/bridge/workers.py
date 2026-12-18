"""线程基类与后台 Worker：索引、管线、统计。"""

import array
import json
import os
import re
import subprocess
import threading
import time
from concurrent.futures import ThreadPoolExecutor

from loglayer.core import FilterLayer, LayerCategory, LayerStage, ProcessedLine
from loglayer.encoding import bom_length, get_encoding_info, rg_encoding_for
from loglayer.rg_command import base_args, build_command, pattern_args

from .signal import Signal
from .rg_process import RgProcessChain
from .search_matching import compute_search_matches, intersect_sorted_indices

# Constants
PROCESS_CLEANUP_TIMEOUT = 0.3  # Seconds to wait for process termination before killing


def _query_stats_config(layer) -> dict | None:
    query = getattr(layer, "query", "")
    if not query:
        return None
    return {
        "query": query,
        "regex": bool(getattr(layer, "regex", False)),
        "caseSensitive": bool(getattr(layer, "caseSensitive", False)),
        "wholeWord": bool(getattr(layer, "wholeWord", False)),
    }


def _levels_stats_config(layer) -> dict | None:
    levels = getattr(layer, "levels", None)
    if not levels:
        return None
    return {
        "query": r"\b(?:" + "|".join(map(re.escape, levels)) + r")\b",
        "regex": True,
        "caseSensitive": False,
    }


def _stats_query_for(layer) -> dict | None:
    """优先走图层能力方法；旧式对象按 query/levels 属性兼容。"""
    method = getattr(layer, "stats_query", None)
    if callable(method):
        return method()
    return _levels_stats_config(layer) or _query_stats_config(layer)


def _is_stats_filter(layer) -> bool:
    """过滤类图层才作为后续统计的父条件（旧式对象按 type 兼容）。"""
    category = getattr(layer, "category", None)
    if category is not None:
        return category == LayerCategory.FILTERING
    return getattr(layer, "type", None) in ("FILTER", "LEVEL")


class CustomThread:
    """A replacement for QThread using threading.Thread."""

    def __init__(self):
        self._thread = None
        self._is_running = False
        self._cancel_event = threading.Event()

    def start(self):
        self._is_running = True
        self._cancel_event.clear()
        self._thread = threading.Thread(target=self.run, daemon=True)
        self._thread.start()

    def isRunning(self):
        return self._thread and self._thread.is_alive()

    def stop(self):
        self._is_running = False
        self._cancel_event.set()

    def wait(self, timeout=None):
        if self._thread:
            self._thread.join(timeout=timeout)

    def cancel(self):
        """Request cancellation of the worker."""
        self._cancel_event.set()

    def is_cancelled(self):
        """Check if cancellation was requested."""
        return self._cancel_event.is_set()

    def run(self):
        raise NotImplementedError()


class IndexingWorker(CustomThread):
    """单阶段完整索引：扫描全部行偏移后一次性 emit finished。

    已移除 preview/partial 两阶段：首次打开完整等待，命中缓存秒开。
    """

    def __init__(self, mmap_obj, size, file_path=None, encoding="utf-8"):
        super().__init__()
        self.finished = Signal(object)
        self.progress = Signal(float)
        self.error = Signal(str)
        self.mmap = mmap_obj
        self.size = size
        self.file_path = file_path
        self.encoding = encoding
        self._is_running = True

    def run(self):
        try:
            start_time = time.time()
            spec = get_encoding_info(self.encoding)
            head = bytes(self.mmap[: min(self.size, 4)])
            skip = bom_length(head, self.encoding)
            offsets = array.array("Q")
            scanned = 0

            if skip < self.size:
                offsets.append(skip)
                pattern = re.compile(re.escape(spec.line_break))
                for m in pattern.finditer(self.mmap, skip):
                    if self.is_cancelled():
                        return
                    offsets.append(m.end())
                    scanned += 1

                    if scanned % 1000000 == 0:
                        progress = min(100, (m.start() / max(1, self.size) * 100))
                        self.progress.emit(progress)

                # Cleanup tail
                if offsets and offsets[-1] >= self.size:
                    offsets.pop()

            total_time = time.time() - start_time
            speed_mbps = self.size / total_time / 1024 / 1024 if total_time > 0 else 0
            print(
                f"[Indexing] Complete: {len(offsets)} lines in {total_time:.2f}s ({speed_mbps:.1f} MB/s)"
            )
            self.finished.emit(
                {
                    "offsets": offsets,
                    "partial": False,
                    "lineCount": len(offsets),
                }
            )

        except Exception as e:
            self.error.emit(str(e))


class PipelineWorker(CustomThread):
    def __init__(
        self,
        rg_path,
        file_path,
        layers,
        search_config=None,
        skip_filter=False,
        precomputed_visible=None,
        precomputed_matches=None,
        bounded_input=None,
        line_base: int = 0,
        line_reader=None,
        time_index_cache=None,
        encoding: str = "utf-8",
    ):
        super().__init__()
        self.finished = Signal(object, object)
        self.progress = Signal(float)
        self.error = Signal(str)
        self.rg_path = rg_path
        self.file_path = file_path
        self.layers = layers
        self.search = search_config
        self.encoding = encoding
        self._rg_encoding = rg_encoding_for(encoding)
        self.skip_filter = skip_filter  # True=仅计算搜索匹配，过滤结果复用缓存
        self.precomputed_visible = precomputed_visible  # skip_filter 时输出的可见行集
        self.precomputed_matches = precomputed_matches  # 搜索缓存命中时跳过 rg 计算
        self._is_running = True
        self._processes = []
        self.bounded_input = bounded_input
        self.line_base = line_base
        self.line_reader = line_reader
        self.time_index_cache = time_index_cache
        # 管线阶段计时（可观测，3.4）：filter_ms/search_ms 由 run() 填充
        self.timing = {
            "filter_ms": 0.0,
            "search_ms": 0.0,
            "prefilter_ms": 0.0,
            "total_ms": 0.0,
        }

    def run(self):
        t_start = time.perf_counter()
        try:
            # rg 不可用时明确报错，避免 build_rg_cmd 以 None 构建 Popen 抛 TypeError
            if not self.rg_path:
                if self._is_running:
                    self.error.emit(
                        "rg unavailable: filter/search pipeline requires ripgrep"
                    )
                return
            native_layers = [l for l in self.layers if l.stage == LayerStage.NATIVE]
            logic_layers = [l for l in self.layers if l.stage == LayerStage.LOGIC]

            search_matches = self._compute_search_matches()

            if self.skip_filter:
                self.timing["total_ms"] = round(
                    (time.perf_counter() - t_start) * 1000, 1
                )
                if self._is_running:
                    self.finished.emit(self.precomputed_visible, search_matches)
                return

            if not native_layers and not logic_layers:
                self.timing["total_ms"] = round(
                    (time.perf_counter() - t_start) * 1000, 1
                )
                if self._is_running:
                    self.finished.emit(None, search_matches)
                return

            if self._requires_ordered_pipeline():
                # TRANSFORM 之后存在 native 过滤：按配置顺序逐行执行，避免 native 提前读取旧内容。
                visible_indices = self._run_ordered_pipeline()
                self.timing["filter_ms"] = round(
                    max(
                        0,
                        (
                            time.perf_counter()
                            - t_start
                            - self.timing["search_ms"] / 1000
                        )
                        * 1000,
                    ),
                    1,
                )
                self.timing["total_ms"] = round(
                    (time.perf_counter() - t_start) * 1000, 1
                )
                if self._is_running:
                    self.finished.emit(visible_indices, search_matches)
                return

            prefiltered = self._build_prefilters(logic_layers)
            if self.is_cancelled():
                return

            remaining_logic = [
                layer for layer in logic_layers if id(layer) not in prefiltered
            ]
            if not native_layers and not remaining_logic and prefiltered:
                combined = self._combine_prefiltered(logic_layers, prefiltered)
                self.timing["total_ms"] = round(
                    (time.perf_counter() - t_start) * 1000, 1
                )
                if self._is_running:
                    self.finished.emit(combined, search_matches)
                return

            visible_indices = self._run_visibility_pipeline(
                native_layers, logic_layers, prefiltered
            )
            self.timing["filter_ms"] = round(
                max(
                    0,
                    (
                        time.perf_counter()
                        - t_start
                        - self.timing["search_ms"] / 1000
                    )
                    * 1000,
                ),
                1,
            )
            self.timing["total_ms"] = round(
                (time.perf_counter() - t_start) * 1000, 1
            )
            if self._is_running:
                self.finished.emit(visible_indices, search_matches)

        except Exception as e:
            if self._is_running:
                self.error.emit(str(e))
        finally:
            self._cleanup_processes()
            if self.bounded_input is not None:
                try:
                    self.bounded_input.finish()
                except OSError:
                    # The primary pipeline error was already emitted.
                    pass

    def _compute_search_matches(self):
        t0 = time.perf_counter()
        if self.precomputed_matches is not None:
            matches = self.precomputed_matches
        else:
            matches = compute_search_matches(
                self.rg_path,
                self.file_path,
                self.search,
                is_cancelled=self.is_cancelled,
                bounded_input=self.bounded_input,
                line_base=self.line_base,
                encoding=self.encoding,
            )
        self.timing["search_ms"] = round((time.perf_counter() - t0) * 1000, 1)
        return matches

    def _requires_ordered_pipeline(self) -> bool:
        """TRANSFORM 之后存在受支持的 native 过滤层时需要按序逐行执行。"""
        seen_transform = False
        ordered_native = False
        for layer in self.layers:
            if getattr(layer, "category", None) == LayerCategory.TRANSFORM:
                seen_transform = True
                continue
            if not seen_transform or getattr(layer, "stage", None) != LayerStage.NATIVE:
                continue
            supports = getattr(layer, "supports_python_filter", None)
            if not (callable(supports) and supports()):
                # 插件 native 层无 Python 回退：保持旧快速路径，避免语义进一步不一致。
                return False
            ordered_native = True
        return ordered_native

    def _run_ordered_pipeline(self):
        cmd_chain = self._build_cmd_chain([])
        with RgProcessChain(
            cmd_chain,
            bounded_input=self.bounded_input,
            stderr=(
                subprocess.DEVNULL
                if self.bounded_input is not None
                else subprocess.PIPE
            ),
            bufsize=1024 * 1024,
        ) as chain:
            self._processes = chain.processes
            visible_indices = self._consume_visible_ordered(chain)
            chain.finish(
                allow_sigpipe=True,
                timeout=5,
                cancelled=self.is_cancelled(),
                context="Filter",
            )
        return visible_indices

    def _consume_visible_ordered(self, chain):
        for layer in self.layers:
            layer.reset()
            prepare_reader = getattr(layer, "prepare_reader", None)
            if callable(prepare_reader):
                prepare_reader(self.line_reader, cache=self.time_index_cache)
        visible_indices = array.array("I")
        if not chain.stdout:
            return visible_indices
        line_count = 0
        for line_bytes in chain.stdout:
            if self.is_cancelled():
                break
            line_str = line_bytes.decode("utf-8", errors="ignore")
            parts = line_str.split(":", 1)
            if len(parts) < 2:
                continue
            try:
                physical_idx = int(parts[0]) - 1 + self.line_base
                content = parts[1]
            except ValueError:
                continue
            is_visible = True
            for layer in self.layers:
                if getattr(layer, "stage", None) == LayerStage.NATIVE:
                    if not layer.filter_line(content, index=physical_idx):
                        is_visible = False
                        break
                    continue
                result = layer.process_line(content)
                content = result.content if isinstance(result, ProcessedLine) else result
                if not layer.filter_line(content, index=physical_idx):
                    is_visible = False
                    break
            if is_visible:
                visible_indices.append(physical_idx)
            line_count += 1
            if line_count % 10000 == 0:
                self.progress.emit(0)
        return visible_indices

    def _build_prefilters(self, logic_layers):
        prefiltered = {}
        enabled = (
            self.line_reader is not None
            and self.line_base == 0
            # bounded_input 从 0 开始时，预过滤行号与 rg 输出仍是同一全量视图
            and (
                self.bounded_input is None
                or getattr(self.bounded_input, "begin", 0) == 0
            )
            and os.environ.get("LOGLAYER_DISABLE_TIME_INDEX") != "1"
        )
        if not enabled:
            return prefiltered

        t0 = time.perf_counter()
        content_mutated = False
        for layer in logic_layers:
            if content_mutated:
                break
            # 转换层或自定义 process_line 会改变后续图层的输入文本，
            # 之后的时间预过滤不再等价于逐行管线，直接回退。
            if getattr(layer, "category", None) == LayerCategory.TRANSFORM:
                content_mutated = True
                continue
            if layer.__class__.process_line is not FilterLayer.process_line:
                content_mutated = True
                continue
            builder = getattr(layer, "build_prefilter", None)
            if builder is None:
                continue
            try:
                result = builder(
                    self.line_reader,
                    cancel=self.is_cancelled,
                    progress=self.progress.emit,
                    cache=self.time_index_cache,
                )
            except Exception as e:
                print(f"[Pipeline] Prefilter error: {e}")
                result = None
            if result is not None:
                prefiltered[id(layer)] = result
        self.timing["prefilter_ms"] = round(
            (time.perf_counter() - t0) * 1000, 1
        )
        return prefiltered

    def _combine_prefiltered(self, logic_layers, prefiltered):
        combined = None
        for layer in logic_layers:
            indices = prefiltered[id(layer)].indices
            combined = (
                indices
                if combined is None
                else intersect_sorted_indices(combined, indices)
            )
        return combined

    def _build_cmd_chain(self, native_layers):
        cmd_chain = []

        def build_rg_cmd(args, is_first):
            cmd = [self.rg_path]
            cmd.extend(
                base_args(
                    line_number=is_first,
                    encoding=self._rg_encoding if is_first else None,
                )
            )
            cmd.extend(args)
            target = (
                "-"
                if not is_first or self.bounded_input is not None
                else self.file_path
            )
            # 统一用 -- 分隔目标，路径以 - 开头也不会被当作选项
            cmd.extend(["--", target])
            return cmd

        for layer in native_layers:
            rg_args = layer.get_rg_args()
            if not rg_args:
                continue
            cmd_chain.append(build_rg_cmd(rg_args, len(cmd_chain) == 0))

        if not cmd_chain:
            # Still need a process to feed the lines if we have logic layers but no native layers
            cmd_chain.append(build_rg_cmd(pattern_args(""), True))
        return cmd_chain

    def _consume_visible(self, chain, logic_layers, prefiltered):
        for layer in logic_layers:
            layer.reset()
            # 依赖文件快照的图层（如 latest 相对时间）在消费前准备 cutoff。
            prepare_reader = getattr(layer, "prepare_reader", None)
            if callable(prepare_reader):
                prepare_reader(self.line_reader, cache=self.time_index_cache)
        visible_indices = array.array("I")
        line_count = 0

        if not chain.stdout:
            return visible_indices

        for line_bytes in chain.stdout:
            if self.is_cancelled():
                break
            line_str = line_bytes.decode("utf-8", errors="ignore")
            parts = line_str.split(":", 1)
            if len(parts) < 2:
                continue
            try:
                physical_idx = int(parts[0]) - 1 + self.line_base
                content = parts[1]
            except ValueError:
                continue

            is_visible = True
            for layer in logic_layers:
                prefilter = prefiltered.get(id(layer))
                if prefilter is not None:
                    if not prefilter.contains(physical_idx):
                        is_visible = False
                        break
                    continue
                res = layer.process_line(content)
                content = (
                    res.content if isinstance(res, ProcessedLine) else res
                )
                if not layer.filter_line(content, index=physical_idx):
                    is_visible = False
                    break

            if is_visible:
                visible_indices.append(physical_idx)

            line_count += 1
            if line_count % 10000 == 0:
                self.progress.emit(0)
        return visible_indices

    def _run_visibility_pipeline(self, native_layers, logic_layers, prefiltered):
        cmd_chain = self._build_cmd_chain(native_layers)
        with RgProcessChain(
            cmd_chain,
            bounded_input=self.bounded_input,
            stderr=(
                subprocess.DEVNULL
                if self.bounded_input is not None
                else subprocess.PIPE
            ),
            bufsize=1024 * 1024,
        ) as chain:
            self._processes = chain.processes
            visible_indices = self._consume_visible(
                chain, logic_layers, prefiltered
            )
            # 下游优先 wait，避免上游 SIGPIPE 掩盖真正的 rg 参数/正则错误。
            chain.finish(
                allow_sigpipe=True,
                timeout=5,
                cancelled=self.is_cancelled(),
                context="Filter",
            )
        return visible_indices

    def run_sync(self):
        """同步执行并返回 (visible_indices, search_matches)；失败抛 OSError。"""
        results = []
        errors = []
        self.finished.connect(lambda *result: results.append(result))
        self.error.connect(errors.append)
        self.run()
        if not results:
            raise OSError(errors[0] if errors else "No pipeline result")
        return results[0]

    def _cleanup_processes(self, timeout=PROCESS_CLEANUP_TIMEOUT):
        """安全清理所有子进程"""
        # 第一遍: 发送 terminate 信号
        for p in self._processes:
            try:
                if p.poll() is None:
                    p.terminate()
            except:
                pass
        # 第二遍: 等待进程退出，超时则强制 kill
        for p in self._processes:
            try:
                p.wait(timeout=timeout)
            except:
                try:
                    p.kill()  # 强制杀死僵尸进程
                except:
                    pass
        self._processes = []


class StatsWorker(CustomThread):
    def __init__(
        self,
        rg_path,
        layers,
        file_path,
        total_lines,
        search_config=None,
        encoding: str = "utf-8",
    ):
        super().__init__()
        self.finished = Signal(str)
        self.error = Signal(str)
        self.rg_path = rg_path
        self.layers = layers
        self.file_path = file_path
        self.total_lines = max(1, total_lines)
        self.search_config = search_config
        self.encoding = encoding
        self._rg_encoding = rg_encoding_for(encoding)
        self._is_running = True
        self._processes = []

    def run(self):
        try:
            # rg 不可用时直接返回空结果（stats 仅依赖 rg，无降级路径）
            if not self.rg_path:
                print("[Stats] rg unavailable, emitting empty stats")
                if self._is_running:
                    self.finished.emit(json.dumps({}))
                return
            tasks = self._collect_tasks()
            results = self._execute_tasks(tasks)
            if self._is_running:
                self.finished.emit(json.dumps(results))
        except Exception as e:
            if self._is_running:
                self.error.emit(str(e))

    def _collect_tasks(self):
        """按图层能力收集统计任务，过滤层同时作为后续图层的父条件。"""
        tasks = []
        active_filters = []
        for layer in self.layers:
            if self.is_cancelled():
                break
            l_id = getattr(layer, "id", None)
            if not l_id:
                continue
            q_conf = _stats_query_for(layer)
            current_filters = list(active_filters)
            if (
                getattr(layer, "enabled", True)
                and _is_stats_filter(layer)
                and q_conf
            ):
                active_filters.append(q_conf)
            if not q_conf:
                continue
            tasks.append((l_id, q_conf, current_filters))

        # Add searching stats as a virtual layer
        if self.search_config and self.search_config.get("query"):
            tasks.append(("search", self.search_config, []))
        return tasks

    def _execute_tasks(self, tasks):
        results = {}
        with ThreadPoolExecutor(max_workers=min(8, os.cpu_count() or 4)) as executor:
            future_to_lid = {
                executor.submit(self._run_layer_stats, l_id, q_conf, filters): l_id
                for l_id, q_conf, filters in tasks
            }
            for future in future_to_lid:
                if self.is_cancelled():
                    break
                try:
                    lid, res = future.result()
                    if lid and res:
                        results[lid] = res
                except Exception as e:
                    print(f"[Stats] Task error: {e}")
        return results

    def _run_layer_stats(self, l_id, q_conf, parent_filters):
        if self.is_cancelled():
            return None, None
        cmd_chain = []
        for index, f in enumerate(parent_filters):
            cmd_chain.append(
                build_command(
                    self.rg_path,
                    f["query"],
                    regex=bool(f.get("regex")),
                    case_sensitive=bool(f.get("caseSensitive")),
                    whole_word=bool(f.get("wholeWord")),
                    encoding=self._rg_encoding if index == 0 else None,
                )
            )
        final_cmd = build_command(
            self.rg_path,
            q_conf["query"],
            regex=bool(q_conf.get("regex")),
            case_sensitive=bool(q_conf.get("caseSensitive")),
            whole_word=bool(q_conf.get("wholeWord")),
            line_number=True,
            encoding=self._rg_encoding if not cmd_chain else None,
        )
        count = 0
        distribution = [0] * 20
        commands = []
        if not cmd_chain:
            commands.append(final_cmd + ["--", self.file_path])
        else:
            commands.append(cmd_chain[0] + ["--", self.file_path])
            for cmd in cmd_chain[1:]:
                commands.append(cmd + ["--", "-"])
            commands.append(final_cmd + ["--", "-"])
        try:
            with RgProcessChain(
                commands,
                stderr=subprocess.PIPE,
                text=True,
                encoding="utf-8",
                errors="ignore",
            ) as chain:
                if chain.stdout:
                    for line in chain.stdout:
                        if self.is_cancelled():
                            break
                        colon_pos = line.find(":")
                        if colon_pos != -1:
                            l_str = line[:colon_pos]
                            if l_str.isdigit():
                                l_num = int(l_str) - 1
                                bucket = min(
                                    19, int((l_num / self.total_lines) * 20)
                                )
                                distribution[bucket] += 1
                                count += 1
                failures = chain.finish(
                    allow_sigpipe=True,
                    timeout=1,
                    check=False,
                    cancelled=self.is_cancelled(),
                )
                if failures:
                    print(f"[Stats] rg failed (exit {failures[0][0]})")
        except Exception as error:
            print(f"[Stats] rg error: {error}")
        max_val = max(distribution) if any(v > 0 for v in distribution) else 0
        norm_dist = [v / max_val if max_val > 0 else 0 for v in distribution]
        return l_id, {"count": count, "distribution": norm_dist}

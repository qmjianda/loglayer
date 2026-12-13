"""LevelStatsService 与图层统计能力验收测试（level-stats-service）。

对应 spec：
- LevelStatsService 拥有文件级统计缓存 / 失效后追加不复活
- 图层以 stats_query() 暴露统计条件，StatsWorker 不依赖类名
"""

import json
import os
import sys
import threading

sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "backend"))

from loglayer.bridge import StatsWorker
from loglayer.bridge.level_stats import LevelStatsService
from loglayer.builtin.level import LevelLayer
from loglayer.core import NativeFilterLayer, RenderingLayer


class RenamedFilterLayer(NativeFilterLayer):
    """类名不是 FilterLayer 的原生过滤子类。"""

    inputs = []

    def __init__(self, query):
        super().__init__({})
        self.id = "filter"
        self.query = query
        self.regex = False
        self.caseSensitive = False
        self.wholeWord = False


class RenamedHighlightLayer(RenderingLayer):
    """类名不是 HighlightLayer 的渲染子类。"""

    inputs = []

    def __init__(self, query):
        super().__init__({})
        self.id = "highlight"
        self.query = query
        self.regex = False
        self.caseSensitive = False
        self.wholeWord = False


class RenamedLevelLayer(LevelLayer):
    """类名不是 LevelLayer 的等级子类。"""


class LegacyFilterLayer:
    """未实现 stats_query() 的旧式过滤对象。"""

    type = "FILTER"
    enabled = True
    regex = False
    caseSensitive = False

    def __init__(self, query):
        self.id = "legacy"
        self.query = query


def _run_stats(rg_path, layers, file_path, total_lines):
    worker = StatsWorker(str(rg_path), layers, str(file_path), total_lines)
    done = threading.Event()
    result = {}

    worker.finished.connect(
        lambda payload: (result.update(stats=json.loads(payload)), done.set())
    )
    worker.error.connect(lambda message: (result.update(error=message), done.set()))
    worker.start()
    assert done.wait(timeout=10), "StatsWorker 超时"
    assert "error" not in result, result.get("error")
    return result["stats"]


def test_renamed_filter_subclass_counts_and_filters_children(rg_path, tmp_path):
    """NativeFilterLayer 子类即使改名也参与统计，并约束后续图层。"""
    path = tmp_path / "subclass.log"
    path.write_text("ERROR hit\nINFO hit\nERROR miss\n", encoding="utf-8")

    stats = _run_stats(
        rg_path,
        [RenamedFilterLayer("ERROR"), RenamedHighlightLayer("hit")],
        path,
        3,
    )

    assert stats["filter"]["count"] == 2
    assert stats["highlight"]["count"] == 1, "渲染层应只统计父过滤后的 ERROR 行"


def test_renamed_level_subclass_uses_level_regex(rg_path, tmp_path):
    """LevelLayer 子类即使改名也按等级正则统计。"""
    path = tmp_path / "level.log"
    path.write_text("ERROR x\nINFO y\nWARN z\n", encoding="utf-8")

    layer = RenamedLevelLayer({"levels": ["ERROR", "WARN"]})
    layer.id = "level"

    stats = _run_stats(rg_path, [layer], path, 3)

    assert stats["level"]["count"] == 2


def test_legacy_layer_without_capability_still_counts(rg_path, tmp_path):
    """无 stats_query() 的旧式图层按 query/type 属性兼容统计。"""
    path = tmp_path / "legacy.log"
    path.write_text("ERROR one\nINFO two\nERROR three\n", encoding="utf-8")

    stats = _run_stats(rg_path, [LegacyFilterLayer("ERROR")], path, 3)

    assert stats["legacy"]["count"] == 2


def test_invalidate_prevents_append_resurrection(tmp_path):
    """invalidate 后 append 不得复活旧统计。"""
    path = tmp_path / "append.log"
    path.write_text("ERROR one\n", encoding="utf-8")
    zero = {level: 0 for level in ["ERROR", "WARN", "INFO", "DEBUG", "TRACE", "FATAL"]}
    zero["ERROR"] = 1
    service = LevelStatsService(lambda _path: dict(zero))

    service.get(str(path))
    old_size = os.path.getsize(path)
    with path.open("ab") as handle:
        handle.write(b"ERROR two\n")
        handle.flush()
        new_size = os.path.getsize(path)

        service.invalidate(str(path))
        assert service.append(str(path), old_size, new_size, handle) is False

    assert service.cache == {}, "失效后不得写入旧统计"

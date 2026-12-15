"""处理图层语义验收：RANGE 物理行号、LEVEL 整词/大小写/TRACE 与统计一致。"""

import json
import threading

from loglayer.bridge import PipelineWorker, StatsWorker
from loglayer.builtin.filter import FilterLayer
from loglayer.builtin.level import LevelLayer
from loglayer.builtin.range import RangeLayer
from loglayer.registry import LayerRegistry


def _run_pipeline(rg_path, path, layers):
    worker = PipelineWorker(rg_path, str(path), layers)
    done = threading.Event()
    results = {}

    def on_finished(visible, matches):
        results["visible"] = list(visible)
        done.set()

    def on_error(message):
        results["error"] = message
        done.set()

    worker.finished.connect(on_finished)
    worker.error.connect(on_error)
    worker.start()
    assert done.wait(timeout=10.0), "管线超时"
    assert "error" not in results, results.get("error")
    return results["visible"]


def _run_stats(rg_path, path, layers, total_lines):
    worker = StatsWorker(rg_path, layers, str(path), total_lines)
    done = threading.Event()
    results = {}

    def on_finished(payload):
        results["stats"] = json.loads(payload)
        done.set()

    def on_error(message):
        results["error"] = message
        done.set()

    worker.finished.connect(on_finished)
    worker.error.connect(on_error)
    worker.start()
    assert done.wait(timeout=10.0), "统计超时"
    assert "error" not in results, results.get("error")
    return results["stats"]


WRITE_LINES = [f"line{i} content" for i in range(1, 7)]


def test_range_uses_physical_line_numbers_with_filter(bridge_instance, tmp_path):
    path = tmp_path / "range.log"
    path.write_text("\n".join(WRITE_LINES) + "\n", encoding="utf-8")
    rg_path = bridge_instance._get_rg_path()

    later_only = FilterLayer(
        {"query": "line[4-6]", "regex": True, "caseSensitive": False}
    )
    range_first_three = RangeLayer({"start": 1, "end": 3})

    # 过滤层只命中物理 4~6 行；范围 1~3 与交集为空（旧实现返回 4~6 行）
    assert _run_pipeline(rg_path, path, [later_only, range_first_three]) == []
    assert _run_pipeline(rg_path, path, [range_first_three, later_only]) == []

    # 过滤层命中 1、2、5、6 行；范围 3~4 与交集为空
    edge_only = FilterLayer(
        {"query": "line(1|2|5|6) ", "regex": True, "caseSensitive": False}
    )
    assert _run_pipeline(rg_path, path, [edge_only, RangeLayer({"start": 3, "end": 4})]) == []

    # 过滤层命中 1、3 行；范围 1~3 保留物理 1、3 行
    odd = FilterLayer({"query": "line(1|3) ", "regex": True, "caseSensitive": False})
    visible = _run_pipeline(rg_path, path, [odd, RangeLayer({"start": 1, "end": 3})])
    assert visible == [0, 2]


def test_range_direct_call_falls_back_to_sequential_index():
    layer = RangeLayer({"start": 2, "end": 3})
    assert layer.filter_line("first") is False
    assert layer.filter_line("second") is True
    assert layer.filter_line("third") is True
    assert layer.filter_line("fourth") is False


def test_range_uses_index_argument_when_available():
    layer = RangeLayer({"start": 2, "end": 3})
    # 直接给出物理索引时，不再依赖调用顺序
    assert layer.filter_line("first", index=0) is False
    assert layer.filter_line("first", index=1) is True
    assert layer.filter_line("first", index=2) is True
    assert layer.filter_line("first", index=3) is False


def test_level_matches_whole_words_case_insensitively(bridge_instance, tmp_path):
    path = tmp_path / "levels.log"
    path.write_text(
        "\n".join(
            [
                "2024-01-01 10:00:00 INFO start",
                "2024-01-01 10:00:01 info lower",
                "2024-01-01 10:00:02 INFORMATION noise",
                "2024-01-01 10:00:03 debugging noise",
                "2024-01-01 10:00:04 TRACE trace",
                "2024-01-01 10:00:05 ERROR error",
            ]
        )
        + "\n",
        encoding="utf-8",
    )
    rg_path = bridge_instance._get_rg_path()

    assert _run_pipeline(rg_path, path, [LevelLayer({"levels": ["INFO"]})]) == [0, 1]
    assert _run_pipeline(rg_path, path, [LevelLayer({"levels": ["TRACE"]})]) == [4]
    assert _run_pipeline(rg_path, path, [LevelLayer({"levels": ["info", "error"]})]) == [
        0,
        1,
        5,
    ]
    assert _run_pipeline(rg_path, path, [LevelLayer({"levels": []})]) == []


def test_level_stats_query_matches_filter_semantics(bridge_instance, tmp_path):
    path = tmp_path / "level_stats.log"
    path.write_text(
        "\n".join(
            [
                "INFO start",
                "info lower",
                "INFORMATION noise",
                "TRACE trace",
                "ERROR error",
            ]
        )
        + "\n",
        encoding="utf-8",
    )
    layer = LevelLayer({"levels": ["INFO", "TRACE"]})
    layer.id = "level"
    rg_path = bridge_instance._get_rg_path()

    visible = _run_pipeline(rg_path, path, [layer])
    assert visible == [0, 1, 3]

    query = layer.stats_query()
    assert query is not None
    assert query["caseSensitive"] is False
    assert query["regex"] is True
    assert "\\b" in query["query"]

    stats = _run_stats(rg_path, path, [layer], total_lines=5)
    assert stats["level"]["count"] == len(visible)


def test_level_schema_includes_trace():
    entries = {item["type"]: item for item in LayerRegistry().get_all_types()}
    level = entries["LEVEL"]
    fields = {field["name"]: field for field in level["ui_schema"]}
    levels = fields["levels"]
    assert "TRACE" in levels["options"]
    assert "TRACE" in levels["value"]

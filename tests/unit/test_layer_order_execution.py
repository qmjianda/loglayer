"""处理层顺序语义与转换层生命周期验收测试。"""

from __future__ import annotations

from loglayer.bridge import PipelineWorker
from loglayer.builtin.filter import FilterLayer
from loglayer.builtin.level import LevelLayer
from loglayer.builtin.replace import ReplaceLayer


def _visible(bridge_instance, tmp_path, lines, layers):
    path = tmp_path / "order.log"
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")
    worker = PipelineWorker(
        bridge_instance._get_rg_path(),
        str(path),
        layers,
    )
    visible, _matches = worker.run_sync()
    return list(visible)


def _replace(find: str, replace: str) -> ReplaceLayer:
    return ReplaceLayer(
        {
            "find": find,
            "replace": replace,
            "regex": False,
            "caseSensitive": True,
            "wholeWord": False,
        }
    )


def test_transform_only_pipeline_runs_and_keeps_all_lines(bridge_instance, tmp_path):
    lines = ["SECRET alpha", "other"]
    layer = _replace("SECRET", "MASKED")
    assert _visible(bridge_instance, tmp_path, lines, [layer]) == [0, 1]


def test_transform_before_native_filter_uses_transformed_content(bridge_instance, tmp_path):
    lines = ["SECRET alpha", "other", "MASKED already"]
    layers = [_replace("SECRET", "MASKED"), FilterLayer({"query": "MASKED"})]

    assert _visible(bridge_instance, tmp_path, lines, layers) == [0, 2]


def test_native_filter_before_transform_uses_original_content(bridge_instance, tmp_path):
    lines = ["SECRET alpha", "MASKED already", "other"]
    layers = [FilterLayer({"query": "MASKED"}), _replace("SECRET", "MASKED")]

    assert _visible(bridge_instance, tmp_path, lines, layers) == [1]


def test_transform_before_level_filter_uses_transformed_content(bridge_instance, tmp_path):
    lines = ["FAIL x", "INFO y"]
    layers = [_replace("FAIL", "ERROR"), LevelLayer({"levels": ["ERROR"]})]

    assert _visible(bridge_instance, tmp_path, lines, layers) == [0]


def test_interleaved_transforms_and_native_filters_execute_in_order(bridge_instance, tmp_path):
    lines = ["A one", "B two", "C three"]
    layers = [
        _replace("A", "B"),
        FilterLayer({"query": "B"}),
        _replace("B", "C"),
        FilterLayer({"query": "C"}),
    ]

    assert _visible(bridge_instance, tmp_path, lines, layers) == [0, 1]


def test_native_filter_python_semantics_match_rg_flags():
    assert FilterLayer({"query": ""}).filter_line("anything") is True

    case_insensitive = FilterLayer({"query": "ERROR"})
    assert case_insensitive.filter_line("error happened") is True
    assert case_insensitive.filter_line("INFORMATION") is False

    case_sensitive = FilterLayer({"query": "ERROR", "caseSensitive": True})
    assert case_sensitive.filter_line("error happened") is False
    assert case_sensitive.filter_line("ERROR happened") is True

    whole_word = FilterLayer({"query": "ERROR", "wholeWord": True})
    assert whole_word.filter_line("ERROR x") is True
    assert whole_word.filter_line("ERRORS x") is False

    invert = FilterLayer({"query": "ERROR", "invert": True})
    assert invert.filter_line("ERROR x") is False
    assert invert.filter_line("INFO y") is True

    regex = FilterLayer({"query": r"err\d+", "regex": True})
    assert regex.filter_line("code err42") is True
    assert regex.filter_line("code err") is False


def test_level_layer_python_semantics_match_rg_filter():
    level = LevelLayer({"levels": ["ERROR"]})
    assert level.filter_line("ERROR failure") is True
    assert level.filter_line("error failure") is True
    assert level.filter_line("ERRORS failure") is False
    assert level.filter_line("INFO boot") is False

    empty = LevelLayer({"levels": []})
    assert empty.filter_line("ERROR failure") is False

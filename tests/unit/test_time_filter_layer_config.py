"""时间过滤图层默认边界与 time_format 语义验收测试。"""

import os
import sys
from datetime import datetime

sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "..", "backend"))

from loglayer.builtin.time import TimeLayer
from loglayer.builtin.time_range import TimeRangeFilterLayer
from loglayer.registry import LayerRegistry


def test_registry_schema_default_bounds_are_empty():
    entries = {item["type"]: item for item in LayerRegistry().get_all_types()}

    def field_value(type_id: str, field_name: str):
        return next(f["value"] for f in entries[type_id]["ui_schema"] if f["name"] == field_name)

    assert field_value("TIME_RANGE", "start") == ""
    assert field_value("TIME_RANGE", "end") == ""
    assert field_value("TIME_RANGE_FILTER", "start_time") == ""
    assert field_value("TIME_RANGE_FILTER", "end_time") == ""


def test_default_layers_are_noop_until_bounds_set():
    for layer in (TimeLayer({}), TimeRangeFilterLayer({})):
        assert layer.filter_line("2025-06-01 12:00:00 INFO modern")
        assert layer.filter_line("2024-01-15T10:30:45 INFO iso")
        assert layer.filter_line("no timestamp")


def test_empty_bounds_keep_all_rows():
    assert TimeLayer({"start": "", "end": ""}).filter_line("2020-01-01 00:00:00 old")
    assert TimeRangeFilterLayer({"start_time": "", "end_time": ""}).filter_line(
        "2020-01-01 00:00:00 old"
    )


def test_single_sided_bounds_work_for_both_layers():
    custom = TimeLayer({"start": "2025-01-01 00:00:00"})
    assert not custom.filter_line("2024-12-31 23:59:59 INFO old")
    assert custom.filter_line("2025-01-01 00:00:00 INFO boundary")
    assert custom.filter_line("2026-06-01 12:00:00 INFO late")

    auto = TimeRangeFilterLayer({"start_time": "2025-01-01T00:00:00"})
    assert not auto.filter_line("2024-12-31T23:59:59 INFO old")
    assert auto.filter_line("2025-01-01 00:00:00 INFO boundary")
    assert auto.filter_line("2030-01-01 00:00:00 INFO late")


def test_custom_time_layer_display_name():
    assert TimeLayer.display_name == "自定义时间范围"


RANGE = {"start_time": "2024-01-01T00:00:00", "end_time": "2024-12-31T23:59:59"}


def test_time_format_iso_only():
    layer = TimeRangeFilterLayer({**RANGE, "time_format": "iso"})
    assert layer.filter_line("2024-06-01T12:00:00 INFO iso")
    assert not layer.filter_line("2024-06-01 12:00:00 INFO standard")
    assert not layer.filter_line("1705312245 INFO unix")


def test_time_format_standard_only():
    layer = TimeRangeFilterLayer({**RANGE, "time_format": "standard"})
    assert layer.filter_line("2024-06-01 12:00:00 INFO standard")
    assert layer.filter_line("2024-06-01 12:00:00,123 INFO log4j")
    assert layer.filter_line("2024-06-01 12:00:00.123 INFO ms")
    assert not layer.filter_line("2024-06-01T12:00:00 INFO iso")


def test_time_format_unix_only():
    layer = TimeRangeFilterLayer(
        {
            "start_time": "1705312200",
            "end_time": "1705312300",
            "time_format": "unix",
        }
    )
    assert layer.filter_line("1705312245 INFO unix")
    standard_same_instant = datetime.fromtimestamp(1705312245).strftime("%Y-%m-%d %H:%M:%S")
    assert not layer.filter_line(f"{standard_same_instant} INFO standard")


def test_time_format_auto_and_unknown_fallback():
    for time_format in ("auto", "bogus"):
        layer = TimeRangeFilterLayer({**RANGE, "time_format": time_format})
        assert layer.filter_line("2024-06-01T12:00:00 INFO iso")
        assert layer.filter_line("2024-06-01 12:00:00 INFO standard")
        assert layer.filter_line("2024-06-01 12:00:00,123 INFO log4j")
        assert layer.filter_line("01/15/2024 10:30:45 INFO us")
        assert layer.filter_line("1705312245 INFO unix")

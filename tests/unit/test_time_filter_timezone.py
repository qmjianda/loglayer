"""时间过滤时区/毫秒/Unix 解析验收测试。"""

from datetime import datetime

from loglayer.builtin.time_range import RelativeTimeFilterLayer, TimeRangeFilterLayer


def test_z_bounds_are_parsed_and_applied():
    layer = TimeRangeFilterLayer(
        {
            "start_time": "2024-01-01T00:00:00Z",
            "end_time": "2024-12-31T23:59:59Z",
        }
    )

    assert layer._start_bound == datetime(2024, 1, 1, 0, 0, 0)
    assert layer._end_bound == datetime(2024, 12, 31, 23, 59, 59)
    assert layer.filter_line("2024-06-01T12:00:00Z INFO inside") is True
    assert layer.filter_line("2023-12-31T23:59:59Z INFO before") is False
    assert layer.filter_line("2025-01-01T00:00:00Z INFO after") is False


def test_offset_bounds_match_z_and_offset_lines():
    layer = TimeRangeFilterLayer(
        {
            "start_time": "2024-01-01T00:00:00+08:00",
            "end_time": "2024-01-01T01:00:00+08:00",
        }
    )

    assert layer.filter_line("2023-12-31T16:30:00Z INFO utc") is True
    assert layer.filter_line("2024-01-01T00:30:00+08:00 INFO offset") is True
    assert layer.filter_line("2023-12-31T15:59:59Z INFO before") is False
    assert layer.filter_line("2024-01-01T01:30:00+08:00 INFO after") is False


def test_millisecond_bounds_and_comma_fraction():
    layer = TimeRangeFilterLayer(
        {
            "start_time": "2024-06-01T12:00:00.100Z",
            "end_time": "2024-06-01T12:00:00.200Z",
        }
    )

    assert layer.filter_line("2024-06-01T12:00:00.150Z INFO inside") is True
    assert layer.filter_line("2024-06-01T12:00:00.050Z INFO before") is False
    assert layer.filter_line("2024-06-01T12:00:00.250Z INFO after") is False

    comma = TimeRangeFilterLayer(
        {
            "start_time": "2024-06-01 12:00:00.100",
            "end_time": "2024-06-01 12:00:00.200",
        }
    )
    assert comma.filter_line("2024-06-01 12:00:00,150 INFO comma") is True


def test_iso_time_format_supports_timezone_suffix():
    layer = TimeRangeFilterLayer(
        {
            "start_time": "2024-01-01T00:00:00Z",
            "end_time": "2024-12-31T23:59:59Z",
            "time_format": "iso",
        }
    )

    assert layer.filter_line("2024-06-01T12:00:00Z INFO iso-z") is True
    assert layer.filter_line("2024-06-01T20:00:00+08:00 INFO iso-offset") is True


def test_unix_millisecond_timestamp_keeps_precision():
    layer = TimeRangeFilterLayer(
        {
            "start_time": "1705312245123",
            "end_time": "1705312245123",
            "time_format": "unix",
        }
    )
    expected = datetime.fromtimestamp(1705312245.123)

    assert layer._extract_timestamp("1705312245123 INFO ms") == expected
    assert layer.filter_line("1705312245123 INFO exact") is True
    assert layer.filter_line("1705312245124 INFO next-ms") is False
    assert layer.filter_line("1705312245 INFO seconds") is False


def test_relative_time_layer_parses_timezone_suffix():
    layer = RelativeTimeFilterLayer({"unit": "hours", "value": "1"})
    layer.cutoff_time = datetime(2024, 1, 1, 0, 0, 0)

    assert layer.filter_line("2024-06-01T12:00:00Z INFO utc") is True
    assert layer.filter_line("2024-06-01T20:00:00+08:00 INFO offset") is True
    assert layer.filter_line("2023-12-31T23:59:59Z INFO old") is False

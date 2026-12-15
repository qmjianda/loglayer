"""相对时间过滤非法配置安全 no-op 验收测试。"""

from datetime import datetime

from loglayer.builtin.time_range import RelativeTimeFilterLayer


def _line(value: str = "2020-01-01T00:00:00Z") -> str:
    return f"{value} INFO test"


def test_invalid_units_are_noop():
    for unit in ("weeks", "", "HOURS"):
        layer = RelativeTimeFilterLayer({"unit": unit, "value": "2"})
        assert layer.cutoff_time is None, unit
        assert layer.filter_line(_line()) is True, unit


def test_invalid_values_are_noop():
    for value in ("0", "-1", "abc", "nan", "inf"):
        layer = RelativeTimeFilterLayer({"unit": "hours", "value": value})
        assert layer.cutoff_time is None, value
        assert layer.filter_line(_line()) is True, value


def test_reset_does_not_revive_invalid_config():
    layer = RelativeTimeFilterLayer({"unit": "weeks", "value": "2"})
    layer.reset()
    assert layer.cutoff_time is None
    assert layer.filter_line(_line()) is True


def test_valid_config_still_filters_by_cutoff():
    layer = RelativeTimeFilterLayer({"unit": "hours", "value": "1"})
    layer.cutoff_time = datetime(2024, 1, 1)

    assert layer.filter_line(_line("2024-06-01T12:00:00Z")) is True
    assert layer.filter_line(_line("2023-12-31T23:59:59Z")) is False

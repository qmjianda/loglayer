"""相对时间过滤 exclude_older 开关语义验收测试。"""

from datetime import datetime

from loglayer.builtin.time_range import RelativeTimeFilterLayer


def _layer(exclude_older: bool) -> RelativeTimeFilterLayer:
    layer = RelativeTimeFilterLayer(
        {"unit": "hours", "value": "1", "exclude_older": exclude_older}
    )
    layer.cutoff_time = datetime(2024, 6, 1)
    return layer


def test_exclude_older_true_drops_old_and_missing():
    layer = _layer(True)
    assert layer.filter_line("2023-01-01T00:00:00Z INFO old") is False
    assert layer.filter_line("no timestamp here") is False
    assert layer.filter_line("2024-06-02T00:00:00Z INFO new") is True


def test_exclude_older_false_keeps_old_and_missing():
    layer = _layer(False)
    assert layer.filter_line("2023-01-01T00:00:00Z INFO old") is True
    assert layer.filter_line("no timestamp here") is True
    assert layer.filter_line("2024-06-02T00:00:00Z INFO new") is True


def test_invalid_config_is_noop_regardless_of_exclude_older():
    for exclude_older in (True, False):
        layer = RelativeTimeFilterLayer(
            {"unit": "weeks", "value": "2", "exclude_older": exclude_older}
        )
        assert layer.filter_line("2023-01-01T00:00:00Z INFO old") is True
        assert layer.filter_line("no timestamp here") is True

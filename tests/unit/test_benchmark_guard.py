import json

import pytest

from tests.benchmarks.benchmark_guard import (
    DEFAULT_THRESHOLDS,
    BenchmarkResultError,
    BenchmarkThresholds,
    evaluate_thresholds,
    parse_result,
)


def _payload(**overrides):
    payload = {
        "fixture_size_bytes": 128,
        "line_count": 4,
        "index_duration_seconds": 0.01,
        "search_duration_seconds": 0.02,
        "encoded_index_duration_seconds": 0.03,
        "json_filter_duration_seconds": 0.04,
    }
    payload.update(overrides)
    return json.dumps(payload)


def test_parse_result_accepts_valid_json() -> None:
    result = parse_result(_payload())

    assert result.fixture_size_bytes == 128
    assert result.line_count == 4
    assert result.index_duration_seconds == 0.01
    assert result.search_duration_seconds == 0.02
    assert result.encoded_index_duration_seconds == 0.03
    assert result.json_filter_duration_seconds == 0.04


@pytest.mark.parametrize(
    "payload",
    [
        "not-json",
        json.dumps({"fixture_size_bytes": 128}),
        _payload(fixture_size_bytes=-1),
        _payload(encoded_index_duration_seconds=0),
        _payload(encoded_index_duration_seconds="fast"),
        _payload(json_filter_duration_seconds=0),
    ],
)
def test_parse_result_rejects_malformed_json(payload: str) -> None:
    with pytest.raises(BenchmarkResultError):
        parse_result(payload)


def test_evaluate_thresholds_reports_index_regression() -> None:
    thresholds = BenchmarkThresholds(
        index_duration_seconds=1.0,
        search_duration_seconds=1.0,
        encoded_index_duration_seconds=1.0,
        json_filter_duration_seconds=1.0,
    )
    result = parse_result(_payload(index_duration_seconds=1.01))

    failures = evaluate_thresholds(result, thresholds)

    assert failures == ("index_duration_seconds=1.010000s exceeds 1.000000s",)


def test_evaluate_thresholds_reports_encoded_index_regression() -> None:
    thresholds = BenchmarkThresholds(
        index_duration_seconds=1.0,
        search_duration_seconds=1.0,
        encoded_index_duration_seconds=0.5,
        json_filter_duration_seconds=1.0,
    )
    result = parse_result(_payload(encoded_index_duration_seconds=0.75))

    failures = evaluate_thresholds(result, thresholds)

    assert failures == (
        "encoded_index_duration_seconds=0.750000s exceeds 0.500000s",
    )


def test_evaluate_thresholds_reports_json_filter_regression() -> None:
    thresholds = BenchmarkThresholds(
        index_duration_seconds=1.0,
        search_duration_seconds=1.0,
        encoded_index_duration_seconds=1.0,
        json_filter_duration_seconds=1.0,
    )
    result = parse_result(_payload(json_filter_duration_seconds=1.5))

    failures = evaluate_thresholds(result, thresholds)

    assert failures == (
        "json_filter_duration_seconds=1.500000s exceeds 1.000000s",
    )


def test_default_thresholds_are_positive() -> None:
    assert DEFAULT_THRESHOLDS.index_duration_seconds > 0
    assert DEFAULT_THRESHOLDS.search_duration_seconds > 0
    assert DEFAULT_THRESHOLDS.encoded_index_duration_seconds > 0
    assert DEFAULT_THRESHOLDS.json_filter_duration_seconds > 0

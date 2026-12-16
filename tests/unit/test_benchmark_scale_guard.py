"""中等规模性能/内存护栏与 heavy e2e 分层契约测试。"""

from pathlib import Path

import pytest

from tests.benchmarks.benchmark_scale_guard import (
    DEFAULT_SIZE_MB,
    ScaleResult,
    ScaleThresholds,
    evaluate_scale_thresholds,
    generate_scale_fixture,
    run_scale_benchmark,
)

REPO_ROOT = Path(__file__).resolve().parents[2]


def test_scale_defaults_are_positive():
    assert DEFAULT_SIZE_MB >= 100
    thresholds = ScaleThresholds()
    assert thresholds.index_duration_seconds > 0
    assert thresholds.search_duration_seconds > 0
    assert thresholds.time_index_build_seconds > 0
    assert thresholds.time_query_duration_seconds > 0
    assert thresholds.peak_rss_mb > 0


def test_evaluate_scale_thresholds_reports_all_regressions():
    result = ScaleResult(
        fixture_size_mb=128.0,
        fixture_size_bytes=128 * 1024 * 1024,
        line_count=100,
        match_count=10,
        time_query_matches=11,
        index_duration_seconds=1.1,
        search_duration_seconds=2.2,
        time_index_build_seconds=3.3,
        time_query_duration_seconds=4.4,
        peak_rss_mb=90.0,
    )
    thresholds = ScaleThresholds(
        index_duration_seconds=1.0,
        search_duration_seconds=2.0,
        time_index_build_seconds=3.0,
        time_query_duration_seconds=4.0,
        peak_rss_mb=80.0,
    )

    failures = evaluate_scale_thresholds(result, thresholds)

    assert failures == (
        "index_duration_seconds=1.100000s exceeds 1.000000s",
        "search_duration_seconds=2.200000s exceeds 2.000000s",
        "time_index_build_seconds=3.300000s exceeds 3.000000s",
        "time_query_duration_seconds=4.400000s exceeds 4.000000s",
        "peak_rss_mb=90.000000 exceeds 80.000000",
    )


def test_generate_scale_fixture_is_deterministic(tmp_path):
    first = tmp_path / "first.log"
    second = tmp_path / "second.log"
    first_lines, first_size = generate_scale_fixture(first, size_mb=0.05)
    second_lines, second_size = generate_scale_fixture(second, size_mb=0.05)

    assert first_lines == second_lines > 0
    assert first_size == second_size >= int(0.05 * 1024 * 1024)
    assert first.read_bytes() == second.read_bytes()
    assert len(first.read_text(encoding="utf-8").splitlines()) == first_lines


def test_run_scale_benchmark_small_fixture_metrics(tmp_path):
    # 小尺寸仅验证测量契约与计数正确性（CI 使用 128MB）
    result = run_scale_benchmark(size_mb=0.05)

    assert result.fixture_size_bytes >= int(0.05 * 1024 * 1024)
    assert result.line_count > 0
    assert result.match_count == (result.line_count + 9) // 10
    assert result.time_query_matches > 0
    assert result.index_duration_seconds > 0
    assert result.search_duration_seconds > 0
    assert result.time_index_build_seconds >= 0
    assert result.time_query_duration_seconds >= 0
    assert result.peak_rss_mb is None or result.peak_rss_mb > 0
    assert not evaluate_scale_thresholds(result)


def test_ci_runs_medium_scale_guard_before_backend_tests():
    ci = (REPO_ROOT / ".github" / "workflows" / "ci.yml").read_text(encoding="utf-8")
    assert "tests/benchmarks/benchmark_scale_guard.py --size-mb 128" in ci
    assert ci.index("benchmark_scale_guard.py") < ci.index("Run backend tests")


def test_heavy_e2e_workflow_is_isolated_and_runs_heavy_suite():
    path = REPO_ROOT / ".github" / "workflows" / "heavy-e2e.yml"
    assert path.is_file(), "缺少独立 heavy e2e workflow"
    text = path.read_text(encoding="utf-8")
    assert "workflow_dispatch" in text
    assert "schedule" in text
    assert "pull_request" not in text
    assert "npm run e2e -- --heavy" in text
    assert "tests/benchmarks/gen_big_file.py" in text
    assert "MemAvailable" in text or "MemTotal" in text
    assert "runs-on" in text


def test_e2e_scripts_support_heavy_mode_validation():
    e2e = (REPO_ROOT / "scripts" / "e2e.sh").read_text(encoding="utf-8")
    env_check = (REPO_ROOT / "scripts" / "e2e-env-check.sh").read_text(encoding="utf-8")
    assert "LOGLAYER_E2E_HEAVY=1" in e2e
    assert "LOGLAYER_E2E_HEAVY" in env_check
    assert "6291456" in env_check
    assert "gen_big_file.py" in env_check

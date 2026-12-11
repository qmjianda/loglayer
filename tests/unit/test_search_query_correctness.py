"""搜索查询正确性回归：regex 参数顺序、字面查询、计数/定位。"""

import os
import sys

import pytest

sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "backend"))

from loglayer.bridge.search_matching import compute_search_matches


@pytest.fixture
def sample(tmp_path):
    path = tmp_path / "search.log"
    path.write_text(
        "Line 0 MATCH\n"
        "Line 1 other\n"
        "Line 999990 MATCH\n"
        "status = 500 request failed\n"
        "A AND B text\n"
        "-ERROR prefixed\n",
        encoding="utf-8",
    )
    return path


def _cfg(query, **overrides):
    config = {"query": query, "regex": False, "caseSensitive": False, "wholeWord": False}
    config.update(overrides)
    return config


def test_regex_case_insensitive_matches(rg_path, sample):
    """默认不区分大小写的正则必须真正执行正则。"""
    matches = compute_search_matches(
        rg_path, str(sample), _cfg("Line (0|999990) MATCH", regex=True)
    )
    assert list(matches) == [0, 2]


def test_regex_case_sensitive_matches(rg_path, sample):
    matches = compute_search_matches(
        rg_path,
        str(sample),
        _cfg("Line (0|999990) MATCH", regex=True, caseSensitive=True),
    )
    assert list(matches) == [0, 2]


def test_regex_whole_word_matches(rg_path, sample):
    matches = compute_search_matches(
        rg_path,
        str(sample),
        _cfg(r"Line\s+\d+\s+MATCH", regex=True, wholeWord=True),
    )
    assert list(matches) == [0, 2]


def test_regex_error_is_not_silent(rg_path, sample):
    """非法正则应由 rg 报错，而不是静默返回空匹配。"""
    with pytest.raises(OSError):
        compute_search_matches(rg_path, str(sample), _cfg("(", regex=True))


def test_literal_equals_is_not_rewritten(rg_path, sample):
    matches = compute_search_matches(rg_path, str(sample), _cfg("status = 500"))
    assert list(matches) == [3]


def test_literal_boolean_words(rg_path, sample):
    matches = compute_search_matches(rg_path, str(sample), _cfg("A AND B"))
    assert list(matches) == [4]


def test_literal_query_starting_with_dash(rg_path, sample):
    """字面查询以 - 开头时必须按原文匹配，而不是被 rg 当成选项。"""
    matches = compute_search_matches(
        rg_path, str(sample), _cfg("-ERROR", caseSensitive=True)
    )
    assert list(matches) == [5]

def test_line_base_offsets_matches(rg_path, sample):
    matches = compute_search_matches(
        rg_path, str(sample), _cfg("Line (0|999990) MATCH", regex=True), line_base=10
    )
    assert list(matches) == [10, 12]

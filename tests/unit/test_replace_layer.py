"""替换图层（TRANSFORM）匹配开关与替换引用语义验收测试。"""

import os
import sys

import pytest

sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "..", "backend"))

from loglayer.builtin.replace import ReplaceLayer


def replace(config, content):
    return ReplaceLayer(config).process_line(content)


def test_default_literal_match_escapes_regex_meta():
    # 默认不开启正则：a.b 只匹配字面量，不应匹配 axb
    assert replace({"find": "a.b", "replace": "X"}, "axb a.b") == "axb X"


def test_literal_match_handles_special_characters():
    # 未开启正则时非法正则字符按字面量处理（旧实现会因编译失败静默不替换）
    assert replace({"find": "[x]", "replace": "Y"}, "a [x] b") == "a Y b"


def test_regex_mode_replaces_with_group_reference():
    assert (
        replace({"find": r"id=(\d+)", "replace": "uid=$1", "regex": True}, "id=42 ok")
        == "uid=42 ok"
    )


def test_braced_group_and_whole_match_references():
    config = {"find": r"(\w+)=(\d+)", "replace": "${2}:$0", "regex": True}
    assert replace(config, "key=7") == "7:key=7"


def test_dollar_escape_outputs_literal_dollar():
    config = {"find": r"id=(\d+)", "replace": "$$$1", "regex": True}
    assert replace(config, "id=42") == "$42"


def test_python_backslash_group_reference_still_works():
    config = {"find": r"(\d+)", "replace": r"<\g<1>>", "regex": True}
    assert replace(config, "v12") == "v<12>"


def test_case_insensitive_by_default_and_case_sensitive_switch():
    assert replace({"find": "foo", "replace": "X"}, "FOO foo") == "X X"
    assert (
        replace({"find": "foo", "replace": "X", "caseSensitive": True}, "FOO foo") == "FOO X"
    )


def test_whole_word_switch():
    assert replace({"find": "cat", "replace": "X", "wholeWord": True}, "cat scatter") == (
        "X scatter"
    )
    assert replace({"find": "cat", "replace": "X"}, "cat scatter") == "X sXter"


@pytest.mark.parametrize(
    ("config", "content"),
    [
        ({"find": "", "replace": "X"}, "unchanged"),
        ({"find": "[", "replace": "X", "regex": True}, "unchanged ["),
        ({"find": r"(a)", "replace": "$9", "regex": True}, "a"),
    ],
)
def test_invalid_config_is_noop(config, content):
    assert replace(config, content) == content

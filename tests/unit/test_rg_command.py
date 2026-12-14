"""统一 ripgrep 命令构造与错误上报验收测试（fix-search-ux-and-rg-integration）。"""

import subprocess

import pytest

from loglayer.rg_command import (
    RipgrepError,
    build_command,
    pattern_args,
    raise_for_returncode,
)


def test_pattern_args_put_flags_before_explicit_pattern():
    args = pattern_args(
        "-ERROR", regex=False, case_sensitive=False, whole_word=True
    )
    assert args[-2:] == ["-e", "-ERROR"]
    assert args.index("-e") == len(args) - 2
    assert "-F" in args and "-i" in args and "-w" in args


def test_build_command_separates_target_with_double_dash(tmp_path):
    target = tmp_path / "a:b.log"
    cmd = build_command(
        "rg",
        "ERROR",
        regex=False,
        case_sensitive=True,
        target=str(target),
        line_number=True,
    )
    assert cmd[cmd.index("-e") + 1] == "ERROR"
    assert cmd[-2:] == ["--", str(target)]


def test_build_command_supports_exclude_globs(tmp_path):
    """工作区搜索可排除依赖/构建等噪音目录。"""
    target = tmp_path / "ws"
    cmd = build_command(
        "rg",
        "ERROR",
        target=str(target),
        exclude_globs=("**/node_modules/**", "**/dist/**"),
    )
    assert cmd.count("--glob") == 2
    assert "!**/node_modules/**" in cmd
    assert "!**/dist/**" in cmd
    assert cmd.index("--glob") < cmd.index("-e")


def test_build_command_can_disable_vcs_ignore(tmp_path):
    """工作区搜索需要搜索被 .gitignore 排除的日志文件。"""
    target = tmp_path / "logs"
    cmd = build_command(
        "rg",
        "ERROR",
        case_sensitive=True,
        target=str(target),
        no_ignore_vcs=True,
    )
    assert "--no-ignore-vcs" in cmd
    assert cmd.index("--no-ignore-vcs") < cmd.index("-e")

    default_cmd = build_command("rg", "ERROR", target=str(target))
    assert "--no-ignore-vcs" not in default_cmd


def test_build_command_accepts_stdin_target():
    cmd = build_command(
        "rg",
        "ERROR",
        regex=False,
        case_sensitive=True,
        target="-",
        line_number=True,
    )
    assert cmd[-2:] == ["--", "-"]


def test_build_command_places_encoding_before_pattern_and_target(tmp_path):
    target = tmp_path / "gbk.log"
    cmd = build_command(
        "rg",
        "错误",
        case_sensitive=True,
        target=str(target),
        line_number=True,
        encoding="gbk",
    )
    assert cmd.count("--encoding") == 1
    encoding_index = cmd.index("--encoding")
    assert cmd[encoding_index + 1] == "gbk"
    assert encoding_index < cmd.index("-e")
    assert cmd[-2:] == ["--", str(target)]


def test_build_command_omits_encoding_when_none(tmp_path):
    cmd = build_command("rg", "ERROR", target=str(tmp_path / "a.log"))
    assert "--encoding" not in cmd


def test_build_command_encoding_searches_gbk_file(rg_path, tmp_path):
    path = tmp_path / "gbk.log"
    path.write_bytes("2026-12-14 10:00:00 ERROR 中文搜索\n".encode("gbk"))
    cmd = build_command(
        rg_path,
        "中文搜索",
        case_sensitive=True,
        line_number=True,
        target=str(path),
        encoding="gbk",
    )
    result = subprocess.run(cmd, capture_output=True, text=True)
    assert result.returncode == 0, result.stderr
    assert "中文搜索" in result.stdout


def test_leading_dash_literal_query_is_not_parsed_as_option(rg_path, tmp_path):
    path = tmp_path / "dash.log"
    path.write_text("ERROR plain\n-ERROR prefixed\n", encoding="utf-8")
    cmd = build_command(
        rg_path,
        "-ERROR",
        regex=False,
        case_sensitive=True,
        line_number=True,
        target=str(path),
    )
    result = subprocess.run(cmd, capture_output=True, text=True)
    assert result.returncode == 0, result.stderr
    assert [line.split(":", 1)[0] for line in result.stdout.splitlines()] == ["2"]


def test_invalid_regex_is_reported(rg_path, tmp_path):
    path = tmp_path / "dash.log"
    path.write_text("ERROR plain\n", encoding="utf-8")
    cmd = build_command(
        rg_path,
        "[",
        regex=True,
        case_sensitive=True,
        line_number=True,
        target=str(path),
    )
    result = subprocess.run(cmd, capture_output=True, text=True)
    with pytest.raises(RipgrepError):
        raise_for_returncode(result.returncode, result.stderr.encode(), "search")


def test_raise_for_returncode_allows_no_match():
    raise_for_returncode(1, b"", "search")
    with pytest.raises(RipgrepError):
        raise_for_returncode(2, b"regex parse error", "search")

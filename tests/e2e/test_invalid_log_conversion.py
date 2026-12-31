"""非法日志文件确认、转换与来源追溯 e2e。

追溯 spec: invalid-log-file-conversion
- 合法编码直开不弹提示；非法文本/含 NUL 打开出现确认对话框且取消无文件；
- 确认后派生文件可打开、可搜索/过滤并显示“已转换 · 来源”，关闭重开仍可追溯；
- 手动选错编码优先切编码不转换；源变化拒绝转换且无半成品。
"""

from __future__ import annotations

import hashlib
import json
import os
import time

import pytest
from playwright.sync_api import expect

from . import helpers

pytestmark = pytest.mark.e2e

INVALID_LINES = [
    b"2026-12-26 10:00:00 ERROR corrupt-token bad \x81\x00 byte\n",
    b"2026-12-26 10:00:01 INFO normal-token ok\n",
]
INVALID_BYTES = b"".join(INVALID_LINES)


def _unexpected_errors(errors):
    return [e for e in errors if "status of 422" not in e]


def _dialog(page):
    return page.get_by_test_id("invalid-log-file-dialog")


def _wait_dialog(page):
    dialog = _dialog(page)
    expect(dialog).to_be_visible(timeout=15000)
    return dialog


def _open_file_ids(page):
    result = helpers.rpc_one(page, {"kind": "list_open_files"})
    return result.get("fileIds") or []


def _inspect_rpc(page, path, encoding=None):
    result = helpers.rpc_one(
        page,
        {
            "kind": "inspect_text_file",
            "path": str(path),
            "encoding": encoding,
        },
    )
    return result["inspection"]


def _wait_converted_file(tmp_path, timeout=10.0):
    converted_dir = tmp_path / ".loglayer" / "converted"
    deadline = time.time() + timeout
    while time.time() < deadline:
        files = sorted(converted_dir.glob("converted-*.log"))
        ready = [p for p in files if p.is_file() and (converted_dir / (p.name + ".json")).is_file()]
        if ready:
            return converted_dir, ready[0]
        time.sleep(0.05)
    raise AssertionError(f"未找到转换派生文件: {converted_dir}")


def _search(page, query):
    page.keyboard.press("Control+f")
    page.wait_for_selector('input[placeholder="查找"]:visible', timeout=10000)
    inp = page.locator('input[placeholder="查找"]:visible')
    inp.fill(query)
    inp.press("Enter")
    page.locator("text=/\\d+ \\/ \\d+/").filter(visible=True).first.wait_for(
        state="visible", timeout=15000
    )


def _close_tab(page, file_name):
    tab = page.locator(f'.dv-default-tab:has-text("{file_name}")').first
    tab.hover(timeout=10000)
    page.wait_for_timeout(200)
    tab.locator('.dv-default-tab-action').first.click(force=True, timeout=10000)
    expect(page.locator(f'.dv-tab:has-text("{file_name}")')).to_have_count(0, timeout=10000)


@pytest.mark.usefixtures("frontend_errors")
def test_legal_encodings_open_directly_without_dialog(page, tmp_path, frontend_errors):
    text = "2026-12-26 10:00:00 ERROR 数据库连接失败 中文内容\n2026-12-26 10:00:01 INFO 正常\n"
    cases = [
        ("legal-utf8.log", text.encode("utf-8"), "数据库连接失败"),
        ("legal-gbk.log", text.encode("gbk"), "数据库连接失败"),
        ("legal-utf16.log", b"\xff\xfe" + text.encode("utf-16-le"), "数据库连接失败"),
    ]
    for name, data, marker in cases:
        path = tmp_path / name
        path.write_bytes(data)
        helpers.open_file_via_picker(page, str(path))
        view = helpers.active_log_view(page, str(path))
        expect(view.get_by_text(marker)).to_be_visible(timeout=15000)
        expect(_dialog(page)).to_have_count(0)
        assert not (tmp_path / ".loglayer" / "converted").exists(), f"{name} 不应生成转换目录"

    assert not _unexpected_errors(frontend_errors), f"前端出现错误: {_unexpected_errors(frontend_errors)}"


@pytest.mark.usefixtures("frontend_errors")
def test_invalid_file_cancel_confirm_converted_and_traceable(page, tmp_path, frontend_errors):
    source = tmp_path / "bad-corrupt.log"
    source.write_bytes(INVALID_BYTES)
    original_bytes = source.read_bytes()

    # 1) 打开出现前端对话框，取消后无请求/无派生文件/无会话
    helpers.choose_file_via_picker(page, str(source))
    dialog = _wait_dialog(page)
    expect(dialog.get_by_text("bad-corrupt.log")).to_be_visible()
    expect(dialog.get_by_text("含有非法字节或 NUL 字符")).to_be_visible()
    preview = dialog.get_by_test_id("invalid-log-preview")
    expect(preview).to_contain_text("\ufffd")
    expect(preview).to_contain_text("\u2400")
    expect(dialog.get_by_label("转换策略")).to_have_value("replace-invalid-nul-v1")
    assert not (tmp_path / ".loglayer" / "converted").exists()
    assert page.locator('.dv-tab:has-text("bad-corrupt.log")').count() == 0

    dialog.get_by_text("关闭", exact=True).click()
    expect(_dialog(page)).to_have_count(0)
    assert not (tmp_path / ".loglayer" / "converted").exists()
    assert _open_file_ids(page) == []

    # 2) 重新打开并显式确认转换
    helpers.choose_file_via_picker(page, str(source))
    dialog = _wait_dialog(page)
    dialog.get_by_role("button", name="创建副本并打开").click()
    expect(_dialog(page)).to_have_count(0, timeout=30000)

    converted_dir, derived = _wait_converted_file(tmp_path)
    helpers.wait_for_active_file(page, str(derived), timeout=30000)
    helpers.wait_for_log_canvas(page, timeout=30000)
    helpers.wait_for_total_lines(page, 2, timeout=15000)
    view = helpers.active_log_view(page, str(derived))
    expect(view.get_by_text("corrupt-token")).to_be_visible(timeout=15000)
    expect(view.get_by_text("normal-token")).to_be_visible(timeout=15000)
    expect(page.get_by_text("已转换 · 来源 bad-corrupt.log")).to_be_visible(timeout=15000)

    # 3) 派生文件内容严格合法 UTF-8、无 BOM/NUL，原文件保持不变，记录完整
    derived_bytes = derived.read_bytes()
    assert not derived_bytes.startswith(b"\xef\xbb\xbf")
    assert b"\x00" not in derived_bytes
    text = derived_bytes.decode("utf-8", "strict")
    assert "\ufffd" in text and "\u2400" in text
    record = json.loads(
        (converted_dir / (derived.name + ".json")).read_text(encoding="utf-8")
    )
    assert record["schemaVersion"] == 1
    assert record["policyId"] == "replace-invalid-nul-v1"
    assert record["sourcePath"] == str(source.resolve())
    assert record["replacements"] == {"invalidBytes": 1, "nulCount": 1, "total": 2}
    assert record["outputSha256"] == hashlib.sha256(derived_bytes).hexdigest()
    assert record["sourceSnapshot"]["cutoffByte"] == len(original_bytes)
    assert source.read_bytes() == original_bytes

    # 4) 展示与搜索/过滤一致：搜索替换字符命中且可过滤到单行
    _search(page, "\ufffd")
    expect(view.locator('mark', has_text="\ufffd").first).to_be_visible(timeout=15000)
    page.locator('button[title^="当前: 仅高亮模式"]').click()
    page.wait_for_function(
        "() => document.querySelectorAll('.log-row').length === 1", timeout=15000
    )
    visible_text = " ".join(page.locator(".log-row-content:visible").all_inner_texts())
    assert "corrupt-token" in visible_text and "normal-token" not in visible_text
    page.locator('input[placeholder="查找"]:visible').click()
    page.keyboard.press("Escape")
    page.keyboard.press("Escape")
    page.wait_for_function(
        "() => document.querySelectorAll('.log-row').length === 2", timeout=15000
    )

    # 5) 源文件后续追加/轮转不影响已打开的派生文件
    with source.open("ab") as stream:
        stream.write(b"2026-12-26 10:05:00 ERROR late-source-line\n")
    replacement = tmp_path / "rotated-source.log"
    replacement.write_bytes(b"rotated\n")
    os.replace(replacement, source)
    page.wait_for_timeout(500)
    expect(view.get_by_text("corrupt-token")).to_be_visible()
    expect(view.get_by_text("late-source-line")).to_have_count(0)
    expect(page.get_by_text("已转换 · 来源 bad-corrupt.log")).to_be_visible()

    # 6) 关闭派生页签后重新打开，来源元数据仍可追溯且不再提示转换
    _close_tab(page, derived.name)
    helpers.open_file_via_picker(page, str(derived))
    expect(_dialog(page)).to_have_count(0)
    expect(page.get_by_text("已转换 · 来源 bad-corrupt.log")).to_be_visible(timeout=15000)
    reopened_view = helpers.active_log_view(page, str(derived))
    expect(reopened_view.get_by_text("corrupt-token")).to_be_visible(timeout=15000)

    assert not _unexpected_errors(frontend_errors), f"前端出现错误: {_unexpected_errors(frontend_errors)}"


@pytest.mark.usefixtures("frontend_errors")
def test_binary_file_strings_fallback_conversion(page, tmp_path, frontend_errors):
    source = tmp_path / "core-dump.log"
    original = (
        b"\x7fELF\x02\x01\x01\x00"
        + b"\x00" * 64
        + b"2026-12-26 10:00:00 ERROR core-token\n\x00"
        + b"ab\x00core-second-token\x00"
        + b"\x00" * 1024
    )
    source.write_bytes(original)

    helpers.choose_file_via_picker(page, str(source))
    dialog = _wait_dialog(page)
    expect(dialog.get_by_text("看起来是二进制文件")).to_be_visible()
    expect(dialog.get_by_label("转换策略")).to_have_value("extract-printable-strings-v1")
    expect(dialog.get_by_role("button", name="创建副本并打开")).to_be_enabled()
    assert not (tmp_path / ".loglayer" / "converted").exists()
    assert page.locator('.dv-tab:has-text("core-dump.log")').count() == 0

    dialog.get_by_role("button", name="创建副本并打开").click()
    expect(_dialog(page)).to_have_count(0, timeout=30000)

    converted_dir, derived = _wait_converted_file(tmp_path)
    helpers.wait_for_active_file(page, str(derived), timeout=30000)
    helpers.wait_for_log_canvas(page, timeout=30000)
    helpers.wait_for_total_lines(page, 2, timeout=15000)
    view = helpers.active_log_view(page, str(derived))
    expect(view.get_by_text("core-token")).to_be_visible(timeout=15000)
    expect(view.get_by_text("core-second-token")).to_be_visible(timeout=15000)
    expect(page.get_by_text("已转换 · 来源 core-dump.log")).to_be_visible(timeout=15000)

    derived_bytes = derived.read_bytes()
    assert derived_bytes == (
        b"2026-12-26 10:00:00 ERROR core-token\ncore-second-token\n"
    )
    record = json.loads(
        (converted_dir / (derived.name + ".json")).read_text(encoding="utf-8")
    )
    assert record["policyId"] == "extract-printable-strings-v1"
    assert record["replacements"] == {"extractedStrings": 2, "total": 2}
    assert record["outputSha256"] == hashlib.sha256(derived_bytes).hexdigest()
    assert source.read_bytes() == original

    assert not _unexpected_errors(frontend_errors), f"前端出现错误: {_unexpected_errors(frontend_errors)}"


@pytest.mark.usefixtures("frontend_errors")
def test_encoding_mismatch_prefers_switching_without_conversion(
    page, tmp_path, frontend_errors
):
    source = tmp_path / "gbk-manual.log"
    source.write_bytes("2026-12-26 10:00:00 ERROR 数据库连接失败\n".encode("gbk"))

    # 显式按 UTF-8 执行严格校验得到结构化 mismatch 与推荐编码（不创建转换产物）
    mismatch = _inspect_rpc(page, source, "utf-8")
    assert mismatch["status"] == "encoding_mismatch"
    assert mismatch["recommendedEncoding"] == "gbk"

    helpers.open_file_via_picker(page, str(source))
    view = helpers.active_log_view(page, str(source))
    expect(view.get_by_text("数据库连接失败")).to_be_visible(timeout=15000)
    select = page.get_by_label("文件编码")
    select.select_option("utf-8")
    expect(page.get_by_text("编码不匹配")).to_be_visible(timeout=10000)
    expect(view.get_by_text("数据库连接失败")).to_be_visible(timeout=10000)
    assert page.get_by_text("已转换 · 来源").count() == 0
    assert not (tmp_path / ".loglayer" / "converted").exists()

    assert not _unexpected_errors(frontend_errors), f"前端出现错误: {_unexpected_errors(frontend_errors)}"


@pytest.mark.usefixtures("frontend_errors")
def test_source_change_after_confirmation_rejects_without_derived_file(
    page, tmp_path, frontend_errors
):
    source = tmp_path / "race-change.log"
    original = INVALID_BYTES
    source.write_bytes(original)
    helpers.choose_file_via_picker(page, str(source))
    dialog = _wait_dialog(page)

    # 确认后、提交前源文件被改写（同长度同 inode，但摘要不同）
    source.write_bytes(original.replace(b"ERROR", b"FATAL"))
    dialog.get_by_role("button", name="创建副本并打开").click()
    expect(dialog.get_by_text("source content changed since confirmation")).to_be_visible(
        timeout=15000
    )
    converted_dir = tmp_path / ".loglayer" / "converted"
    assert not converted_dir.exists() or list(converted_dir.glob("*")) == []
    assert page.locator('.dv-tab:has-text("race-change.log")').count() == 0
    assert _open_file_ids(page) == []

    dialog.get_by_text("关闭", exact=True).click()
    assert not _unexpected_errors(frontend_errors), f"前端出现错误: {_unexpected_errors(frontend_errors)}"

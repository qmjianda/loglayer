"""非法日志文件确认、转换与来源追溯 e2e。

追溯 spec: invalid-log-file-conversion
- 合法编码直开不弹提示；非法文本/含 NUL 打开出现确认对话框且取消无文件；
- 确认后派生文件可打开、可搜索/过滤并显示“已转换 · 来源”，关闭重开仍可追溯；
- 手动选错编码优先切编码不转换；转换失败/取消/源变化可见且无半成品。
"""

from __future__ import annotations

import hashlib
import json
import os
import time

import pytest
import requests
from playwright.sync_api import expect

from . import helpers

pytestmark = pytest.mark.e2e

BASE_URL = "http://127.0.0.1:12345"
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
    expect(dialog.get_by_label("损坏字节处理策略")).to_have_value("replace-invalid-nul-v1")
    assert not (tmp_path / ".loglayer" / "converted").exists()
    assert page.locator('.dv-tab:has-text("bad-corrupt.log")').count() == 0

    dialog.get_by_text("关闭", exact=True).click()
    expect(_dialog(page)).to_have_count(0)
    assert not (tmp_path / ".loglayer" / "converted").exists()
    assert requests.get(f"{BASE_URL}/api/open_files", timeout=5).json()["file_ids"] == []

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
def test_encoding_mismatch_dialog_prefers_switching_without_conversion(
    page, tmp_path, frontend_errors
):
    source = tmp_path / "gbk-manual.log"
    source.write_bytes("2026-12-26 10:00:00 ERROR 数据库连接失败\n".encode("gbk"))
    mismatch = requests.post(
        f"{BASE_URL}/api/inspect_text_file",
        json={"file_path": str(source), "encoding": "utf-8"},
        timeout=10,
    ).json()
    assert mismatch["status"] == "encoding_mismatch"
    assert mismatch["recommendedEncoding"] == "gbk"

    open_requests: list[dict] = []

    def handle_open(route):
        body = json.loads(route.request.post_data or "{}")
        open_requests.append(body)
        if not body.get("encoding"):
            route.fulfill(
                status=422,
                content_type="application/json",
                body=json.dumps(
                    {
                        "ok": False,
                        "code": "encoding_mismatch",
                        "status": "encoding_mismatch",
                        "inspection": mismatch,
                    }
                ),
            )
            return
        route.continue_()

    page.route("**/api/open_file", handle_open)
    helpers.choose_file_via_picker(page, str(source))
    dialog = _wait_dialog(page)
    expect(dialog.get_by_text("编码不匹配")).to_be_visible()
    expect(dialog.get_by_role("button", name="推荐编码：gbk")).to_be_visible()
    assert dialog.get_by_role("button", name="创建副本并打开").is_disabled()

    dialog.get_by_role("button", name="推荐编码：gbk").click()
    dialog.get_by_role("button", name="按所选编码重新检查").click()

    helpers.wait_for_active_file(page, str(source), timeout=30000)
    view = helpers.active_log_view(page, str(source))
    expect(view.get_by_text("数据库连接失败")).to_be_visible(timeout=15000)
    expect(_dialog(page)).to_have_count(0)
    assert not (tmp_path / ".loglayer" / "converted").exists()
    assert page.get_by_text("已转换 · 来源").count() == 0
    assert len(open_requests) >= 2
    assert open_requests[1].get("encoding") == "gbk"

    assert not _unexpected_errors(frontend_errors), f"前端出现错误: {_unexpected_errors(frontend_errors)}"


@pytest.mark.usefixtures("frontend_errors")
def test_conversion_failure_and_cancel_are_visible_without_artifacts(
    page, tmp_path, frontend_errors
):
    existing = tmp_path / "existing.log"
    existing.write_text("2026-12-26 INFO existing-line\n", encoding="utf-8")
    source = tmp_path / "bad-mock.log"
    source.write_bytes(INVALID_BYTES)
    helpers.open_file_via_picker(page, str(existing))
    existing_view = helpers.active_log_view(page, str(existing))
    expect(existing_view.get_by_text("existing-line")).to_be_visible(timeout=15000)

    starts = {"count": 0}

    def handle_start(route):
        starts["count"] += 1
        op_id = f"conv-mock-{starts['count']}"
        route.fulfill(
            status=200,
            content_type="application/json",
            body=json.dumps(
                {
                    "ok": True,
                    "operation": {"operationId": op_id, "status": "queued", "progress": 0},
                }
            ),
        )

    def handle_status(route):
        op_id = route.request.url.rsplit("/", 1)[-1]
        if op_id.endswith("-1"):
            body = {
                "operationId": op_id,
                "status": "failed",
                "progress": 0,
                "code": "source_changed",
                "error": "源文件在确认后发生变化",
            }
        else:
            body = {"operationId": op_id, "status": "running", "progress": 0.25}
        route.fulfill(status=200, content_type="application/json", body=json.dumps(body))

    def handle_cancel(route):
        body = json.loads(route.request.post_data or "{}")
        route.fulfill(
            status=200,
            content_type="application/json",
            body=json.dumps(
                {
                    "operationId": body.get("operation_id"),
                    "status": "cancelled",
                    "progress": 0.25,
                }
            ),
        )

    page.route("**/api/convert_invalid_log", handle_start)
    page.route("**/api/convert_invalid_log/cancel", handle_cancel)
    page.route("**/api/convert_log_file/*", handle_status)

    helpers.choose_file_via_picker(page, str(source))
    dialog = _wait_dialog(page)
    dialog.get_by_role("button", name="创建副本并打开").click()
    expect(dialog.get_by_text("源文件在确认后发生变化")).to_be_visible(timeout=15000)
    expect(existing_view.get_by_text("existing-line")).to_be_visible()
    expect(page.locator('.dv-tab:has-text("bad-mock.log")')).to_have_count(0)
    assert not (tmp_path / ".loglayer" / "converted").exists()

    # 失败后可重试：第二次进入运行中并可取消
    dialog.get_by_role("button", name="创建副本并打开").click()
    cancel_button = dialog.get_by_role("button", name="取消转换")
    expect(cancel_button).to_be_visible(timeout=15000)
    cancel_button.click()
    expect(dialog.get_by_text("转换已取消，原文件未被修改")).to_be_visible(timeout=15000)
    assert starts["count"] == 2
    assert not (tmp_path / ".loglayer" / "converted").exists()
    assert page.locator('.dv-tab:has-text("bad-mock.log")').count() == 0
    expect(existing_view.get_by_text("existing-line")).to_be_visible()

    dialog.get_by_text("关闭", exact=True).click()
    expect(_dialog(page)).to_have_count(0)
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
    assert requests.get(f"{BASE_URL}/api/open_files", timeout=5).json()["file_ids"] == []

    dialog.get_by_text("关闭", exact=True).click()
    assert not _unexpected_errors(frontend_errors), f"前端出现错误: {_unexpected_errors(frontend_errors)}"

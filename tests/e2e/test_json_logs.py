"""JSON Lines 结构化日志 e2e：识别、字段入口过滤与移除图层。"""

import pytest
from playwright.sync_api import expect

from . import helpers

pytestmark = pytest.mark.e2e

LINES = [
    '{"level":"INFO","message":"启动完成","env":"prod"}',
    '{"level":"ERROR","message":"数据库连接失败","env":"prod","user":{"name":"alice"}}',
    "not a json line",
    '{"level":"INFO","message":"重试","env":"staging","user":{"name":"bob"}}',
    '{"level":"INFO","message":"心跳","env":"prod"}',
    '{"level":"INFO","message":"关闭","env":"prod"}',
]


@pytest.fixture()
def json_log(tmp_path):
    path = tmp_path / "structured.jsonl"
    path.write_text("\n".join(LINES) + "\n", encoding="utf-8")
    return path


@pytest.mark.usefixtures("frontend_errors")
def test_json_lines_structured_render_and_field_filter(page, json_log, frontend_errors):
    helpers.open_file_via_picker(page, str(json_log))
    view = page.locator('[data-logviewer="true"]:visible')
    expect(view.get_by_text("数据库连接失败")).to_be_visible()

    # 可见 JSON 行按 key/value 分段着色（保留原文本）
    colored = view.locator('.log-row-content span[style*="color"]')
    expect(colored.first).to_be_visible(timeout=15000)
    assert colored.count() >= 2

    # 字段路径列表来自采样元数据；纯文本行不会出现在字段入口
    fields_section = page.get_by_test_id("json-fields-section")
    expect(fields_section).to_be_visible(timeout=15000)
    field_button = fields_section.get_by_role("button", name="按字段 user.name 过滤")
    expect(field_button).to_be_visible()

    # 点击字段生成预填配置的 JSON 字段过滤图层并执行过滤
    field_button.click()
    expect(page.get_by_label("字段路径")).to_have_value("user.name")
    expect(page.get_by_label("运算符")).to_have_value("exists")
    expect(view.get_by_text("数据库连接失败")).to_be_visible(timeout=15000)
    expect(view.get_by_text("启动完成")).to_have_count(0, timeout=15000)
    expect(view.get_by_text("not a json line")).to_have_count(0, timeout=15000)

    # 移除图层后恢复完整视图
    page.get_by_role("button", name="删除").first.click()
    expect(view.get_by_text("启动完成")).to_be_visible(timeout=15000)
    expect(view.get_by_text("not a json line")).to_be_visible(timeout=15000)

    # 展开字段候选值并点击值生成 equals 过滤图层
    level_toggle = fields_section.get_by_role("button", name="显示字段 level 的候选值")
    expect(level_toggle).to_be_visible()
    level_toggle.click()
    value_button = fields_section.get_by_role("button", name="按字段 level 等于 INFO 过滤")
    expect(value_button).to_be_visible()
    value_button.click()
    expect(page.get_by_label("字段路径")).to_have_value("level")
    expect(page.get_by_label("运算符")).to_have_value("equals")
    expect(page.get_by_label("匹配值")).to_have_value("INFO")
    expect(view.get_by_text("启动完成")).to_be_visible(timeout=15000)
    expect(view.get_by_text("数据库连接失败")).to_have_count(0, timeout=15000)
    expect(view.get_by_text("not a json line")).to_have_count(0, timeout=15000)

    assert not frontend_errors, f"前端出现错误: {frontend_errors}"


@pytest.mark.usefixtures("frontend_errors")
def test_multiline_json_filter_shows_format_warning(page, tmp_path, frontend_errors):
    """多行格式化 JSON：添加 JSON Lines 过滤图层时明确提示格式不支持与转换命令。"""
    path = tmp_path / "package.json"
    path.write_text(
        '{\n  "name": "loglayer",\n  "private": true,\n  "version": "0.3.0"\n}\n',
        encoding="utf-8",
    )
    helpers.open_file_via_picker(page, str(path))

    page.locator('button[title="添加图层"]').first.click(timeout=10000)
    page.get_by_text("核心图层", exact=True).wait_for(state="visible", timeout=5000)
    page.locator('button:has-text("JSON Lines 字段过滤")').first.click(timeout=10000)

    warning = page.get_by_test_id("json-lines-format-warning")
    expect(warning).to_be_visible(timeout=15000)
    expect(warning).to_contain_text("当前文件不是 JSON Lines 格式")
    expect(warning).to_contain_text("多行格式化 JSON")
    expect(warning).to_contain_text("jq -c . input.json > output.jsonl")

    # 分隔条可键盘调整并更新 aria-valuenow
    separator = page.get_by_role("separator", name="调整图层配置区高度")
    before = int(separator.get_attribute("aria-valuenow") or "0")
    separator.focus()
    page.keyboard.press("ArrowDown")
    expect(separator).to_have_attribute("aria-valuenow", str(before + 16))
    page.keyboard.press("ArrowUp")
    expect(separator).to_have_attribute("aria-valuenow", str(before))

    assert not frontend_errors, f"前端出现错误: {frontend_errors}"

import os

import pytest
from playwright.sync_api import expect

from . import helpers

pytestmark = pytest.mark.e2e


@pytest.fixture()
def level_log(tmp_path):
    path = tmp_path / "levels.log"
    path.write_text("INFO boot\nERROR failure\nWARN slow\n", encoding="utf-8")
    return path


@pytest.mark.usefixtures("frontend_errors")
def test_command_entry_is_horizontally_centered(page, frontend_errors):
    button = page.locator('button[title^="搜索命令"]')
    expect(button).to_be_visible()
    delta = page.evaluate(
        """() => {
            const node = document.querySelector('button[title^="搜索命令"]');
            if (!node) return 9999;
            const rect = node.getBoundingClientRect();
            return Math.abs((rect.left + rect.right) / 2 - window.innerWidth / 2);
        }"""
    )
    assert delta <= 2, f"命令入口中心偏移 {delta}px"
    assert not frontend_errors, f"前端出现错误: {frontend_errors}"


@pytest.mark.usefixtures("frontend_errors")
def test_click_level_stat_filters_and_removes_chip(page, level_log, frontend_errors):
    helpers.open_file_via_picker(page, str(level_log))
    view = page.locator('[data-logviewer="true"]:visible')
    expect(view.get_by_text("INFO boot")).to_be_visible()

    tabbar = page.locator(".dv-tabs-and-actions-container").first
    before_top = tabbar.bounding_box()["y"]

    page.get_by_title("点击添加 ERROR 等级过滤").click()
    bar = page.get_by_test_id("filter-bar")
    expect(bar).to_be_visible()
    expect(bar.get_by_text("等级：ERROR")).to_be_visible()
    expect(view.get_by_text("ERROR failure")).to_be_visible()
    expect(view.get_by_text("INFO boot")).to_have_count(0)

    after_top = tabbar.bounding_box()["y"]
    assert abs(after_top - before_top) < 1, (
        f"添加过滤条件后标签栏纵向位移 {after_top - before_top}px"
    )

    page.get_by_label("移除过滤图层 等级快速过滤").click()
    expect(view.get_by_text("INFO boot")).to_be_visible()
    bar = page.get_by_test_id("filter-bar")
    expect(bar).to_be_visible()
    expect(bar).to_have_attribute("data-empty", "true")
    expect(bar.get_by_text("无过滤条件")).to_be_visible()
    assert not frontend_errors, f"前端出现错误: {frontend_errors}"


@pytest.mark.usefixtures("frontend_errors")
def test_inactive_tab_close_button_visible(page, tmp_path, frontend_errors):
    first = tmp_path / "first.log"
    second = tmp_path / "second.log"
    first.write_text("first line\n", encoding="utf-8")
    second.write_text("second line\n", encoding="utf-8")

    helpers.open_file_via_picker(page, str(first))
    helpers.open_file_via_picker(page, str(second))

    page.mouse.move(0, 0)
    inactive_tab = page.locator('.dv-tab:has-text("first.log")').first
    close_button = inactive_tab.locator(".dv-default-tab-action")
    expect(close_button).to_be_visible()
    close_button.click()
    expect(page.locator('.dv-tab:has-text("first.log")')).to_have_count(0)
    expect(page.locator('.dv-tab:has-text("second.log")')).to_be_visible()
    assert not frontend_errors, f"前端出现错误: {frontend_errors}"


@pytest.mark.usefixtures("frontend_errors")
def test_workspace_search_opens_file_at_line(page, tmp_path, frontend_errors):
    root = tmp_path / "workspace"
    root.mkdir()
    (root / "a.log").write_text("alpha boot\nERROR alpha failure\n", encoding="utf-8")
    (root / "b.log").write_text(
        "".join(f"beta line {i}\n" for i in range(79))
        + "ERROR beta deep\n"
        + "beta tail\n",
        encoding="utf-8",
    )

    page.locator('button:has-text("浏览并打开")').first.click()
    page.wait_for_selector(".rpp-input", timeout=10000)
    page.locator(".rpp-input").first.fill(str(root).replace("\\", "/") + "/")
    page.get_by_role("button", name="选择此文件夹").click()
    page.get_by_role("button", name="工作区搜索").click()

    page.get_by_label("搜索工作区日志").fill("ERROR")
    page.get_by_label("搜索工作区日志").press("Enter")
    results = page.get_by_test_id("workspace-result")
    expect(results).to_have_count(2, timeout=30000)
    page.get_by_test_id("workspace-result").filter(has_text="ERROR beta deep").click()

    expect(page.locator('.dv-tab.dv-active-tab:has-text("b.log")')).to_be_visible(timeout=15000)
    view = helpers.active_log_view(page, str(root / "b.log"), timeout=15000)
    expect(view.get_by_text("ERROR beta deep")).to_be_visible(timeout=10000)
    expect(view.locator('mark', has_text="ERROR").first).to_be_visible(timeout=10000)
    expect(view.locator('[data-highlighted="true"]')).to_have_count(1)

    # 打开帮助不应清空侧栏的工作区搜索结果
    page.get_by_role("button", name="帮助与 API").click()
    expect(page.get_by_text("LogLayer 使用手册")).to_be_visible()
    expect(results).to_have_count(2)
    page.get_by_role("button", name="工作区搜索").click()
    expect(helpers.active_log_view(page, str(root / "b.log"))).to_be_visible()
    expect(results).to_have_count(2)
    assert not frontend_errors, f"前端出现错误: {frontend_errors}"


@pytest.mark.usefixtures("frontend_errors")
def test_export_filtered_view_downloads_txt(page, level_log, frontend_errors):
    helpers.open_file_via_picker(page, str(level_log))
    page.keyboard.press("Control+f")
    page.locator('input[placeholder="查找"]:visible').fill("ERROR")
    page.get_by_role("button", name="高亮").click()
    expect(page.get_by_role("button", name="过滤", exact=True)).to_be_visible()
    expect(page.get_by_text("INFO boot")).to_have_count(0, timeout=10000)
    page.keyboard.press("Escape")

    page.keyboard.press("Control+Shift+p")
    page.get_by_placeholder("搜索命令…").fill("导出当前视图 (TXT)")
    with page.expect_download(timeout=20000) as download_info:
        page.keyboard.press("Enter")
    download = download_info.value
    assert download.suggested_filename.endswith(".txt")
    path = download.path()
    assert path
    with open(path, encoding="utf-8") as stream:
        content = stream.read()
    assert "ERROR failure" in content
    assert "INFO boot" not in content
    assert not frontend_errors, f"前端出现错误: {frontend_errors}"


@pytest.mark.usefixtures("frontend_errors")
def test_tab_badges_reopen_and_recent_file(page, level_log, frontend_errors):
    helpers.open_file_via_picker(page, str(level_log))
    page.locator('button[title*="监视"]:visible').first.click()
    tab = page.get_by_test_id("log-tab").first
    expect(tab).to_have_attribute("data-watch", "true")

    page.keyboard.press("Control+f")
    page.locator('input[placeholder="查找"]:visible').fill("ERROR")
    page.get_by_role("button", name="高亮").click()
    expect(tab).to_have_attribute("data-filtering", "true")
    page.get_by_role("button", name="过滤", exact=True).click()
    expect(tab).to_have_attribute("data-filtering", "false")
    page.keyboard.press("Escape")

    tab.hover()
    page.get_by_label("关闭标签").first.click()
    expect(page.locator('.dv-tab:has-text("levels.log")')).to_have_count(0)

    page.keyboard.press("Control+Alt+t")
    expect(page.locator('.dv-tab:has-text("levels.log")')).to_be_visible(timeout=10000)
    assert not frontend_errors, f"前端出现错误: {frontend_errors}"


@pytest.mark.usefixtures("frontend_errors")
def test_recent_file_ui_reopens_closed_file(page, level_log, frontend_errors):
    helpers.open_file_via_picker(page, str(level_log))
    tab = page.get_by_test_id("log-tab").first
    tab.hover()
    page.get_by_label("关闭标签").first.click()
    expect(page.locator('.dv-tab:has-text("levels.log")')).to_have_count(0)

    recent = page.get_by_test_id("recent-file").first
    expect(recent).to_be_visible(timeout=5000)
    recent.click()
    expect(page.locator('.dv-tab:has-text("levels.log")')).to_be_visible(timeout=10000)
    assert not frontend_errors, f"前端出现错误: {frontend_errors}"


@pytest.mark.usefixtures("frontend_errors")
def test_copy_line_with_number(page, level_log, frontend_errors):
    helpers.open_file_via_picker(page, str(level_log))
    row = page.locator(".log-row").first
    row.click(button="right")
    page.get_by_text("复制整行（含行号）", exact=True).click()
    page.get_by_text("已复制整行（含行号）").first.wait_for(state="visible", timeout=5000)
    copied = page.evaluate("() => navigator.clipboard.readText()")
    assert copied.startswith("1: ")
    assert "INFO boot" in copied
    assert not frontend_errors, f"前端出现错误: {frontend_errors}"

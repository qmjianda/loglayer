"""
UI 产品化交互验收（Playwright）。

追溯 spec:
- dockview-split → 标签页面板操作菜单 / 面板操作的命令与快捷键
- shortcut-discovery → 快捷键面板搜索 / 命令面板入口
- app-shell-controls → 顶部命令入口 / 浅色主题浮层可读

前置：backend(12345)+vite(3000)，conftest 自动启动或复用。
"""

import os
import tempfile

import pytest

from . import helpers

pytestmark = pytest.mark.e2e


@pytest.fixture()
def log_file():
    with tempfile.TemporaryDirectory() as d:
        path = os.path.join(d, "ui_productization.log")
        with open(path, "w", encoding="utf-8") as f:
            for i in range(50):
                f.write(f"line {i} productization target\n")
        yield path


def _open_log(page, path):
    helpers.open_file_via_picker(page, path, timeout=120000)
    page.wait_for_selector(".log-row:visible", timeout=60000)


def _first_tab(page):
    return page.locator(".dv-tab").first


@pytest.mark.usefixtures("frontend_errors")
def test_tab_context_menu_split_and_copy_path(page, log_file, frontend_errors):
    """右键标签页可分屏，并复制真实文件路径。"""
    _open_log(page, log_file)
    tab = _first_tab(page)

    tab.click(button="right")
    split = page.get_by_text("向右分屏", exact=True)
    split.wait_for(state="visible", timeout=5000)
    split.click()

    page.wait_for_function(
        "() => document.querySelectorAll('[data-logviewer]').length >= 2",
        timeout=15000,
    )
    assert page.locator('.dv-tab:has-text("ui_productization.log")').count() >= 2

    # 复制路径：右键第一个 tab
    _first_tab(page).click(button="right")
    copy_item = page.get_by_text("复制文件路径", exact=True)
    copy_item.wait_for(state="visible", timeout=5000)
    copy_item.click()
    page.get_by_text("已复制").first.wait_for(state="visible", timeout=5000)

    copied = page.evaluate("() => navigator.clipboard.readText()")
    assert copied == log_file
    assert not frontend_errors, f"前端出现错误: {frontend_errors}"


@pytest.mark.usefixtures("frontend_errors")
def test_top_bar_command_center_and_split(page, log_file, frontend_errors):
    """顶部命令入口打开命令面板，分屏按钮复制当前面板。"""
    _open_log(page, log_file)

    page.get_by_label("向右分屏").click()
    page.wait_for_function(
        "() => document.querySelectorAll('[data-logviewer]').length >= 2",
        timeout=15000,
    )
    assert page.locator('.dv-tab:has-text("ui_productization.log")').count() >= 2

    page.get_by_role("button", name="搜索命令… Ctrl + Shift + P").click()
    page.get_by_test_id("command-palette").wait_for(state="visible", timeout=5000)
    assert not frontend_errors, f"前端出现错误: {frontend_errors}"


@pytest.mark.usefixtures("frontend_errors")
def test_shortcuts_panel_search_and_command_palette(page, frontend_errors):
    """? 打开可搜索快捷键面板，F1 打开命令面板并可搜索分屏命令。"""
    page.keyboard.press("?")
    panel = page.get_by_text("键盘快捷键")
    panel.wait_for(state="visible", timeout=5000)

    search = page.get_by_placeholder("搜索快捷键")
    search.fill("分屏")
    page.get_by_text("向右分屏", exact=True).wait_for(state="visible", timeout=5000)
    page.get_by_text("向下分屏", exact=True).wait_for(state="visible", timeout=5000)
    assert page.get_by_text("开始或停止文件监视").count() == 0

    page.get_by_label("关闭快捷键面板").click()

    page.keyboard.press("F1")
    command_search = page.get_by_placeholder("搜索命令…")
    command_search.wait_for(state="visible", timeout=5000)
    command_search.fill("分屏")
    page.get_by_text("向右分屏", exact=True).wait_for(state="visible", timeout=5000)
    page.get_by_text("向下分屏", exact=True).wait_for(state="visible", timeout=5000)

    page.keyboard.press("Escape")
    assert not frontend_errors, f"前端出现错误: {frontend_errors}"


@pytest.mark.usefixtures("frontend_errors")
def test_light_theme_command_palette_contrast(page, frontend_errors):
    """浅色主题下命令面板使用浅色背景，文字保持可读。"""
    page.keyboard.press("Control+,")
    page.get_by_text("设置", exact=True).wait_for(state="visible", timeout=5000)
    page.get_by_role("button", name="外观").click()
    page.get_by_role("button", name="浅色").click()
    page.get_by_test_id("settings-panel").get_by_role("button", name="保存").click()

    page.keyboard.press("Control+Shift+p")
    palette = page.get_by_test_id("command-palette")
    palette.wait_for(state="visible", timeout=5000)

    bg = palette.evaluate("(el) => getComputedStyle(el).backgroundColor")
    fg = palette.evaluate("(el) => getComputedStyle(el).color")
    assert bg == "rgb(255, 255, 255)", f"命令面板应使用浅色背景，实际 {bg}"
    assert fg == "rgb(15, 23, 42)", f"命令面板文字应使用浅色主题前景色，实际 {fg}"

    page.keyboard.press("Escape")
    page.keyboard.press("?")
    shortcuts = page.get_by_test_id("keyboard-shortcuts-panel")
    shortcuts.wait_for(state="visible", timeout=5000)
    assert shortcuts.evaluate("(el) => getComputedStyle(el).backgroundColor") == "rgb(255, 255, 255)"
    page.get_by_label("关闭快捷键面板").click()

    page.keyboard.press("Control+,")
    settings = page.get_by_test_id("settings-panel")
    settings.wait_for(state="visible", timeout=5000)
    assert settings.evaluate("(el) => getComputedStyle(el).backgroundColor") == "rgb(255, 255, 255)"

    assert not frontend_errors, f"前端出现错误: {frontend_errors}"


@pytest.mark.usefixtures("frontend_errors")
def test_clickable_buttons_pointer_cursor(page, frontend_errors):
    """可点击按钮默认使用 pointer 光标，避免桌面端出现不可点击的箭头光标。"""
    page.wait_for_selector('button[aria-label="搜索"]', timeout=30000)
    cursors = page.evaluate(
        """() => ['搜索', '工作区', '设置'].map((label) => {
            const el = document.querySelector(`button[aria-label="${label}"]`);
            return [label, el ? getComputedStyle(el).cursor : null];
        })"""
    )
    assert all(cursor == 'pointer' for _, cursor in cursors), cursors
    assert not frontend_errors, f"前端出现错误: {frontend_errors}"

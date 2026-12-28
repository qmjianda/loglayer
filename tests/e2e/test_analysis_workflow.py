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
def test_inspector_summary_removed_no_level_stats(page, level_log, frontend_errors):
    stats_requests = []
    page.on(
        "websocket",
        lambda ws: ws.on(
            "framesent",
            lambda payload: stats_requests.append(str(payload))
            if "get_log_level_stats" in str(payload)
            else None,
        ),
    )
    helpers.open_file_via_picker(page, str(level_log))
    view = page.locator('[data-logviewer="true"]:visible')
    expect(view.get_by_text("INFO boot")).to_be_visible()

    inspector = page.locator('[class*="group/inspector"]')
    expect(inspector.get_by_test_id("inspector-file-header")).to_be_visible()
    expect(inspector.get_by_test_id("inspector-config-empty")).to_be_visible()
    expect(inspector.get_by_test_id("summary-stats")).to_have_count(0)
    expect(inspector.get_by_test_id("summary-skeleton")).to_have_count(0)
    expect(inspector.get_by_title("点击添加 ERROR 等级过滤")).to_have_count(0)
    assert stats_requests == [], f"打开文件不应自动拉取级别统计: {stats_requests}"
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


@pytest.mark.usefixtures("frontend_errors")
def test_context_menu_requires_loaded_line_and_supports_light_theme(page, level_log, frontend_errors):
    helpers.open_file_via_picker(page, str(level_log))
    row = page.locator(".log-row").first
    expect(row).to_be_visible()
    viewer = page.locator('[data-logviewer="true"]:visible').first
    viewer_box = viewer.bounding_box()
    last_row_box = page.locator(".log-row").last.bounding_box()
    assert viewer_box and last_row_box
    # 空白区域右键（无选区、无日志行）不弹出空菜单
    page.mouse.click(
        viewer_box["x"] + 80,
        last_row_box["y"] + last_row_box["height"] + 40,
        button="right",
    )
    expect(page.locator(".context-menu-popup")).to_have_count(0)

    # 浅色主题下日志行右键菜单使用浅色主题 token
    page.keyboard.press("Control+,")
    page.get_by_text("设置", exact=True).wait_for(state="visible", timeout=5000)
    page.get_by_role("button", name="外观").click()
    page.get_by_role("button", name="浅色").click()
    page.get_by_test_id("settings-panel").get_by_role("button", name="保存").click()
    row.click(button="right")
    menu = page.locator(".context-menu-popup")
    expect(menu).to_be_visible(timeout=5000)
    assert menu.evaluate("(el) => getComputedStyle(el).backgroundColor") == "rgb(255, 255, 255)"
    first_item = menu.get_by_role("menuitem").first
    assert first_item.evaluate("(el) => getComputedStyle(el).color") == "rgb(15, 23, 42)"
    page.keyboard.press("Escape")
    expect(page.locator(".context-menu-popup")).to_have_count(0)

    # 浅色主题下添加图层菜单同样使用浅色主题 token
    add_button = page.locator('button[title="添加图层"]:visible').first
    add_button.click()
    add_menu = page.get_by_role("menu", name="添加图层")
    expect(add_menu).to_be_visible(timeout=5000)
    assert add_menu.evaluate("(el) => getComputedStyle(el).backgroundColor") == "rgb(255, 255, 255)"
    assert (
        add_menu.get_by_role("menuitem").first.evaluate("(el) => getComputedStyle(el).color")
        == "rgb(15, 23, 42)"
    )
    page.keyboard.press("Escape")
    expect(add_menu).to_have_count(0)
    assert not frontend_errors, f"前端出现错误: {frontend_errors}"


@pytest.mark.usefixtures("frontend_errors")
def test_highlight_submenu_hierarchical_keyboard(page, level_log, frontend_errors):
    helpers.open_file_via_picker(page, str(level_log))
    row = page.locator(".log-row").first
    expect(row).to_be_visible()
    page.evaluate(
        """() => {
            const row = document.querySelector('.log-row');
            const range = document.createRange();
            range.selectNodeContents(row);
            const selection = window.getSelection();
            selection.removeAllRanges();
            selection.addRange(range);
        }"""
    )
    row.click(button="right")
    menu = page.locator(".context-menu-popup")
    expect(menu).to_be_visible(timeout=5000)
    highlight = menu.get_by_role("menuitem", name="高亮", exact=True)
    expect(highlight).to_be_visible()
    highlight.focus()
    page.keyboard.press("ArrowRight")

    submenu = page.get_by_role("menu", name="高亮颜色")
    expect(submenu).to_be_visible(timeout=5000)
    expect(highlight).to_have_attribute("aria-expanded", "true")
    assert page.evaluate(
        "() => !!document.activeElement?.closest('[aria-label=\"高亮颜色\"]')"
    ), "ArrowRight 应将焦点移入高亮色板子菜单"

    # 子菜单内 ArrowLeft 仅收起子菜单并把焦点归还触发项，不关闭右键菜单
    page.keyboard.press("ArrowLeft")
    expect(submenu).to_have_count(0)
    expect(menu).to_be_visible()
    expect(highlight).to_be_focused()
    expect(highlight).to_have_attribute("aria-expanded", "false")

    # 子菜单内 Escape 同样只收起子菜单（逐层关闭）
    page.keyboard.press("ArrowRight")
    expect(submenu).to_be_visible()
    page.keyboard.press("Escape")
    expect(submenu).to_have_count(0)
    expect(menu).to_be_visible()
    expect(highlight).to_be_focused()

    # 子菜单已收起后再次 Escape 才关闭整棵右键菜单
    page.keyboard.press("Escape")
    expect(page.locator(".context-menu-popup")).to_have_count(0)
    assert not frontend_errors, f"前端出现错误: {frontend_errors}"


@pytest.mark.usefixtures("frontend_errors")
def test_context_menu_traps_tab_and_returns_focus(page, level_log, frontend_errors):
    helpers.open_file_via_picker(page, str(level_log))
    row = page.locator(".log-row").first
    expect(row).to_be_visible()
    add_button = page.locator('button[title="添加图层"]:visible').first
    add_button.focus()
    row.click(button="right")
    menu = page.locator(".context-menu-popup")
    expect(menu).to_be_visible(timeout=5000)

    # 打开后焦点位于首个菜单项；Shift+Tab 在菜单内循环，不逃逸到页面其他控件
    assert page.evaluate(
        "() => !!document.activeElement?.closest('.context-menu-popup')"
    ), "右键菜单打开后焦点应位于菜单内"
    page.keyboard.press("Shift+Tab")
    assert page.evaluate(
        "() => !!document.activeElement?.closest('.context-menu-popup')"
    ), "Shift+Tab 应将焦点限制在菜单内"

    # 右键按下时浏览器将焦点移到可聚焦的日志视图容器；关闭后应归还到该容器而非 body
    page.keyboard.press("Escape")
    expect(page.locator(".context-menu-popup")).to_have_count(0)
    assert page.evaluate("() => document.activeElement?.getAttribute('data-logviewer')") == "true"

    # 添加图层菜单：菜单 ARIA 语义 + 方向键 roving 聚焦 + Escape 关闭归还触发焦点
    add_button.click()
    add_menu = page.get_by_role("menu", name="添加图层")
    expect(add_menu).to_be_visible(timeout=5000)
    assert add_button.get_attribute("aria-haspopup") == "menu"
    assert add_button.get_attribute("aria-expanded") == "true"
    items = add_menu.get_by_role("menuitem")
    assert items.count() >= 2
    expect(items.first).to_be_focused()
    expect(add_menu.locator('[role="menuitem"][tabindex="0"]')).to_have_count(1)
    page.keyboard.press("ArrowDown")
    expect(items.nth(1)).to_be_focused()
    expect(add_menu.locator('[role="menuitem"][tabindex="0"]')).to_have_count(1)
    page.keyboard.press("End")
    expect(items.last).to_be_focused()
    page.keyboard.press("Home")
    expect(items.first).to_be_focused()
    page.keyboard.press("Escape")
    expect(add_menu).to_have_count(0)
    assert add_button.get_attribute("aria-expanded") == "false"
    assert page.evaluate("() => document.activeElement?.getAttribute('title')") == "添加图层"
    assert not frontend_errors, f"前端出现错误: {frontend_errors}"

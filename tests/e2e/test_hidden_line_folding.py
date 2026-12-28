"""
隐藏行折叠/展开 e2e 验收：
- 非前导隐藏段折叠到上一行可见日志（gutter 折叠控件 + 行末 ⋯，无可见计数文案）
- 前导/全隐藏保留紧凑 ⋯ 占位行，点击展开为淡化上下文，首行可折叠
- 虚拟行号稳定、上下文行虚拟列为空、状态栏计数不变且显示隐藏段数
- Ctrl+G 物理行号跳转隐藏行自动展开；搜索结果隐藏匹配/书签跳转自动展开
"""

import os

import pytest
from playwright.sync_api import expect

from . import helpers

pytestmark = pytest.mark.e2e


def _filter_by_search(page, query: str):
    page.keyboard.press("Control+f")
    inp = page.locator('input[placeholder="查找"]:visible')
    inp.wait_for(state="visible", timeout=10000)
    inp.fill(query)
    inp.press("Enter")
    page.wait_for_timeout(300)
    page.locator('button[title^="当前: 仅高亮模式"]').first.click()
    page.wait_for_timeout(500)
    page.keyboard.press("Escape")
    page.wait_for_timeout(200)


def _add_filter_layer(page, query: str):
    page.locator('button[title="添加图层"]').first.click(timeout=10000)
    page.wait_for_timeout(300)
    page.locator('button:has-text("过滤图层")').first.click(timeout=10000)
    page.wait_for_timeout(500)
    inp = page.locator('input[placeholder="搜索模式"]').first
    inp.wait_for(state="visible", timeout=10000)
    inp.click()
    inp.fill(query)
    page.wait_for_timeout(500)


def _row_phys(page):
    return page.evaluate(
        """() => Array.from(document.querySelectorAll('[data-logviewer="true"]:not([style*="visibility: hidden"]) .log-row'))
            .map(el => el.getAttribute('data-physical-index'))"""
    )


@pytest.fixture()
def folding_log(tmp_path):
    path = tmp_path / "folding.log"
    lines = [
        "INFO noise before 1",
        "INFO noise before 2",
        "ERROR keep first",
        "INFO hidden between 1",
        "INFO hidden between 2",
        "ERROR keep second",
        "INFO hidden after 1",
        "INFO hidden after 2",
    ]
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")
    return path


@pytest.mark.usefixtures("frontend_errors")
def test_hidden_lines_fold_to_previous_visible_line(page, folding_log, frontend_errors):
    helpers.open_file_via_picker(page, str(folding_log))
    helpers.wait_for_log_canvas(page)
    _filter_by_search(page, "ERROR")

    view = helpers.active_log_view(page, str(folding_log))
    page.wait_for_function(
        """() => {
            const view = document.querySelector('[data-logviewer="true"]');
            return view && view.querySelectorAll('.log-row').length === 2;
        }""",
        timeout=15000,
    )

    # 前导隐藏段（物理行 1-2）为独立紧凑占位节点，不占用 .log-row 数量
    placeholder = page.locator(".log-fold-placeholder")
    expect(placeholder).to_have_count(1)
    placeholder_text = placeholder.inner_text()
    assert "⋯" in placeholder_text
    assert "行被过滤" not in placeholder_text
    assert "物理行" not in placeholder_text
    assert "点击展开" not in placeholder_text
    assert placeholder.get_attribute("aria-label") and "2" in placeholder.get_attribute("aria-label")

    # 可见行物理号为 3、6；虚拟号稳定为 1、2
    phys = page.evaluate(
        """() => Array.from(document.querySelectorAll('.log-row .gutter-physical'))
            .map(el => el.textContent.trim())"""
    )
    assert phys == ["3", "6"], f"可见行物理号异常: {phys}"
    virt = page.evaluate(
        """() => Array.from(document.querySelectorAll('.log-row .gutter-virtual'))
            .map(el => el.textContent.trim())"""
    )
    assert virt == ["1", "2"], f"虚拟号异常: {virt}"

    # 非前导隐藏段折叠到上一行日志：两行锚点均有折叠按钮与行末 ⋯，无可见计数文案
    expect(page.locator(".log-row .log-fold-button")).to_have_count(2)
    expect(page.locator(".log-row .log-fold-badge")).to_have_count(2)
    row_text = page.locator(".log-row").first.inner_text()
    assert "行被过滤" not in row_text and "点击展开" not in row_text  # no visible count/hint

    # 状态栏：可见/原始 + 隐藏段数；不暴露显示行数
    expect(page.get_by_test_id("status-line-counts")).to_have_text("2/8")
    expect(page.get_by_test_id("status-hidden-runs")).to_have_text("隐藏 3 段")

    # 展开非前导隐藏段（物理行 4-5，0-based 索引 3-4）：插入淡化上下文，虚拟号留空，状态栏数字不变
    anchor = page.locator('.log-row[data-physical-index="2"]')
    anchor.locator(".log-fold-button").click()
    page.wait_for_function(
        """() => document.querySelectorAll('.log-row[data-log-context="true"]').length >= 2""",
        timeout=10000,
    )
    context_phys = page.evaluate(
        """() => Array.from(document.querySelectorAll('.log-row[data-log-context="true"]'))
            .map(el => el.getAttribute('data-physical-index'))"""
    )
    assert "3" in context_phys and "4" in context_phys
    anchor = page.locator('.log-row[data-physical-index="2"]')
    expect(anchor.locator(".log-fold-button")).to_have_attribute("aria-expanded", "true")
    expect(anchor.locator(".log-fold-badge")).to_have_count(0)
    context_row = page.locator('.log-row[data-physical-index="3"]')
    assert context_row.locator(".gutter-virtual").inner_text().strip() == ""
    context_bg = context_row.evaluate("(el) => getComputedStyle(el).backgroundColor")
    visible_bg = anchor.evaluate("(el) => getComputedStyle(el).backgroundColor")
    assert context_bg != visible_bg, "上下文行背景应与普通可见行区分"
    expect(page.get_by_test_id("status-line-counts")).to_have_text("2/8")
    expect(page.get_by_test_id("status-hidden-runs")).to_have_text("隐藏 3 段")

    # 折叠恢复
    anchor.locator(".log-fold-button").click()
    page.wait_for_function(
        """() => document.querySelectorAll('.log-row[data-log-context="true"]').length === 0""",
        timeout=10000,
    )

    # 展开前导隐藏段：占位行被真实上下文行替换，首行显示可折叠控件
    placeholder.click()
    page.wait_for_function(
        """() => !document.querySelector('.log-fold-placeholder')
            && document.querySelectorAll('.log-row[data-log-context="true"]').length >= 2""",
        timeout=10000,
    )
    first_context = page.locator('.log-row[data-physical-index="0"]')
    expect(first_context).to_have_count(1)
    expect(first_context.locator(".log-fold-button")).to_have_attribute("aria-expanded", "true")
    # 首行可折叠
    first_context.locator(".log-fold-button").click()
    page.wait_for_function(
        """() => document.querySelectorAll('.log-fold-placeholder').length === 1""",
        timeout=10000,
    )

    assert not frontend_errors, f"前端出现错误: {frontend_errors}"


@pytest.mark.usefixtures("frontend_errors")
def test_ctrl_g_physical_hidden_line_auto_expands(page, folding_log, frontend_errors):
    helpers.open_file_via_picker(page, str(folding_log))
    helpers.wait_for_log_canvas(page)
    _filter_by_search(page, "ERROR")
    page.wait_for_function("() => document.querySelectorAll('.log-row').length === 2", timeout=15000)

    page.keyboard.press("Control+g")
    inp = page.locator('input[placeholder^="输入行号"]')
    inp.wait_for(state="visible", timeout=5000)
    inp.fill("4")
    inp.press("Enter")

    page.wait_for_function(
        """() => {
            const row = document.querySelector('.log-row[data-physical-index="3"]');
            return row && row.getAttribute('data-highlighted') === 'true';
        }""",
        timeout=10000,
    )
    expect(page.locator('.log-row[data-physical-index="3"]')).to_have_attribute(
        "data-log-context", "true"
    )
    expect(page.get_by_title("跳转到行 (Ctrl+G)")).to_contain_text("行 4")
    expect(page.get_by_test_id("status-line-counts")).to_have_text("2/8")
    expect(page.get_by_test_id("status-hidden-runs")).to_have_text("隐藏 3 段")
    assert not frontend_errors, f"前端出现错误: {frontend_errors}"


@pytest.mark.usefixtures("frontend_errors")
def test_hidden_search_match_f3_and_bookmark_auto_expand(page, tmp_path, frontend_errors):
    log = tmp_path / "hidden-match.log"
    log.write_text(
        "INFO keep alpha\nERROR hidden match\nINFO keep beta\n",
        encoding="utf-8",
    )
    helpers.open_file_via_picker(page, str(log))
    helpers.wait_for_log_canvas(page)
    _add_filter_layer(page, "keep")
    page.wait_for_function(
        """() => document.querySelectorAll('[data-logviewer="true"] .log-row').length === 2""",
        timeout=15000,
    )

    # 默认关闭：折叠隐藏匹配不计入匹配，F3 不会展开隐藏行
    page.keyboard.press("Control+f")
    inp = page.locator('input[placeholder="查找"]:visible')
    inp.fill("ERROR")
    page.wait_for_timeout(400)
    expect(page.get_by_text("无结果", exact=True)).to_be_visible(timeout=10000)
    page.keyboard.press("Escape")
    page.wait_for_timeout(300)
    page.keyboard.press("F3")
    page.wait_for_timeout(500)
    expect(page.locator('.log-row[data-physical-index="1"]')).to_have_count(0)

    # 开启“搜索折叠行”后隐藏命中计入匹配，F3 自动展开并高亮
    page.keyboard.press("Control+f")
    inp = page.locator('input[placeholder="查找"]:visible')
    toggle = page.get_by_role("button", name="搜索折叠行")
    expect(toggle).to_have_attribute("aria-pressed", "false")
    toggle.click()
    expect(toggle).to_have_attribute("aria-pressed", "true")
    expect(page.get_by_text("1 / 1", exact=True)).to_be_visible(timeout=10000)
    page.wait_for_function(
        """() => {
            const row = document.querySelector('.log-row[data-physical-index="1"]');
            return row && row.getAttribute('data-highlighted') === 'true';
        }""",
        timeout=10000,
    )
    page.keyboard.press("Escape")
    hidden_row = page.locator('.log-row[data-physical-index="1"]')
    expect(hidden_row).to_have_attribute("data-log-context", "true")
    expect(hidden_row.locator("mark")).to_contain_text("ERROR")
    expect(page.get_by_test_id("status-line-counts")).to_have_text("2/3")
    expect(page.get_by_test_id("status-hidden-runs")).to_have_text("隐藏 1 段")

    # 为隐藏上下文行添加书签后折叠，再点击书签应自动展开并定位
    hidden_row.locator(".gutter-star").click()
    page.wait_for_timeout(300)
    anchor = page.locator('.log-row[data-physical-index="0"]')
    anchor.locator(".log-fold-button").click()
    page.wait_for_function(
        """() => document.querySelectorAll('.log-row[data-log-context="true"]').length === 0""",
        timeout=10000,
    )

    # F3 自动展开并高亮隐藏匹配
    page.keyboard.press("F3")
    page.wait_for_function(
        """() => {
            const row = document.querySelector('.log-row[data-physical-index="1"]');
            return row && row.getAttribute('data-log-context') === 'true'
                && row.getAttribute('data-highlighted') === 'true';
        }""",
        timeout=10000,
    )
    anchor = page.locator('.log-row[data-physical-index="0"]')
    anchor.locator(".log-fold-button").click()
    page.wait_for_function(
        """() => document.querySelectorAll('.log-row[data-log-context="true"]').length === 0""",
        timeout=10000,
    )

    page.locator(':text-is("书签")').first.click()
    bookmark = page.locator('span.text-theme-warning:text-is("#2")')
    bookmark.wait_for(state="visible", timeout=10000)
    bookmark.click()
    page.wait_for_function(
        """() => {
            const row = document.querySelector('.log-row[data-physical-index="1"]');
            return row && row.getAttribute('data-log-context') === 'true'
                && row.getAttribute('data-highlighted') === 'true';
        }""",
        timeout=10000,
    )
    assert not frontend_errors, f"前端出现错误: {frontend_errors}"


@pytest.mark.usefixtures("frontend_errors")
def test_hidden_search_result_panel_click_auto_expands(page, tmp_path, frontend_errors):
    log = tmp_path / "hidden-result.log"
    log.write_text(
        "INFO keep alpha\nERROR hidden match\nINFO keep beta\n",
        encoding="utf-8",
    )
    helpers.open_file_via_picker(page, str(log))
    helpers.wait_for_log_canvas(page)
    _add_filter_layer(page, "keep")
    page.wait_for_function(
        """() => document.querySelectorAll('[data-logviewer="true"] .log-row').length === 2""",
        timeout=15000,
    )

    page.keyboard.press("Control+f")
    inp = page.locator('input[placeholder="查找"]:visible')
    inp.fill("ERROR")
    inp.press("Enter")
    page.keyboard.press("Escape")
    page.wait_for_timeout(400)

    page.get_by_role("button", name="搜索", exact=True).click()
    # 默认关闭：隐藏匹配不出现在搜索结果列表中
    expect(page.locator('button:has-text("ERROR hidden match")')).to_have_count(0)
    page.get_by_role("button", name="搜索折叠行").click()
    result = page.locator('button:has-text("ERROR hidden match")').first
    result.wait_for(state="visible", timeout=10000)
    expect(result).to_contain_text("已隐藏")
    result.click()

    page.wait_for_function(
        """() => {
            const row = document.querySelector('.log-row[data-physical-index="1"]');
            return row && row.getAttribute('data-log-context') === 'true'
                && row.getAttribute('data-highlighted') === 'true';
        }""",
        timeout=10000,
    )
    expect(page.get_by_test_id("status-hidden-runs")).to_have_text("隐藏 1 段")
    assert not frontend_errors, f"前端出现错误: {frontend_errors}"


@pytest.mark.usefixtures("frontend_errors")
def test_search_and_toggle_preserve_expanded_fold(page, tmp_path, frontend_errors):
    log = tmp_path / "preserve-fold.log"
    log.write_text(
        "ERROR keep first\nINFO hidden match\nERROR keep second\n",
        encoding="utf-8",
    )
    helpers.open_file_via_picker(page, str(log))
    helpers.wait_for_log_canvas(page)
    _add_filter_layer(page, "keep")
    page.wait_for_function(
        """() => document.querySelectorAll('[data-logviewer="true"] .log-row').length === 2""",
        timeout=15000,
    )

    anchor = page.locator('.log-row[data-physical-index="0"]')
    anchor.locator(".log-fold-button").click()
    page.wait_for_function(
        """() => {
            const row = document.querySelector('.log-row[data-physical-index="1"]');
            return row && row.getAttribute('data-log-context') === 'true';
        }""",
        timeout=10000,
    )

    # 搜索、修改查询、切换“搜索折叠行”与清空搜索都不应收起已展开折叠段
    page.keyboard.press("Control+f")
    inp = page.locator('input[placeholder="查找"]:visible')
    inp.fill("INFO")
    page.wait_for_timeout(400)
    expect(page.locator('.log-row[data-physical-index="1"]')).to_be_visible()
    expect(
        page.locator('.log-row[data-physical-index="0"] .log-fold-button')
    ).to_have_attribute("aria-expanded", "true")

    inp.fill("ERROR")
    page.wait_for_timeout(400)
    expect(page.locator('.log-row[data-physical-index="1"]')).to_be_visible()
    expect(
        page.locator('.log-row[data-physical-index="0"] .log-fold-button')
    ).to_have_attribute("aria-expanded", "true")

    toggle = page.get_by_role("button", name="搜索折叠行")
    toggle.click()
    expect(toggle).to_have_attribute("aria-pressed", "true")
    page.wait_for_timeout(500)
    expect(page.locator('.log-row[data-physical-index="1"]')).to_be_visible()
    expect(
        page.locator('.log-row[data-physical-index="0"] .log-fold-button')
    ).to_have_attribute("aria-expanded", "true")

    inp.fill("")
    page.wait_for_timeout(400)
    expect(page.locator('.log-row[data-physical-index="1"]')).to_be_visible()
    expect(
        page.locator('.log-row[data-physical-index="0"] .log-fold-button')
    ).to_have_attribute("aria-expanded", "true")
    assert not frontend_errors, f"前端出现错误: {frontend_errors}"


@pytest.mark.usefixtures("frontend_errors")
def test_expanded_context_match_becomes_searchable_when_toggle_off(
    page, tmp_path, frontend_errors
):
    log = tmp_path / "expanded-match.log"
    log.write_text(
        "ERROR keep first\nINFO hidden match\nERROR keep second\n",
        encoding="utf-8",
    )
    helpers.open_file_via_picker(page, str(log))
    helpers.wait_for_log_canvas(page)
    _add_filter_layer(page, "keep")
    page.wait_for_function(
        """() => document.querySelectorAll('[data-logviewer="true"] .log-row').length === 2""",
        timeout=15000,
    )

    page.keyboard.press("Control+f")
    inp = page.locator('input[placeholder="查找"]:visible')
    inp.fill("INFO")
    page.wait_for_timeout(400)
    expect(page.get_by_text("无结果", exact=True)).to_be_visible(timeout=10000)

    # 展开隐藏段后该段内命中进入匹配计数（列表/计数同步）
    anchor = page.locator('.log-row[data-physical-index="0"]')
    anchor.locator(".log-fold-button").click()
    page.wait_for_function(
        """() => {
            const row = document.querySelector('.log-row[data-physical-index="1"]');
            return row && row.getAttribute('data-log-context') === 'true';
        }""",
        timeout=10000,
    )
    expect(page.get_by_text("0 / 1", exact=True)).to_be_visible(timeout=10000)
    context = page.locator('.log-row[data-physical-index="1"]')
    expect(context.locator("mark")).to_contain_text("INFO")
    page.get_by_role("button", name="下一个匹配项").click()
    page.wait_for_function(
        """() => {
            const row = document.querySelector('.log-row[data-physical-index="1"]');
            return row && row.getAttribute('data-highlighted') === 'true';
        }""",
        timeout=10000,
    )
    assert not frontend_errors, f"前端出现错误: {frontend_errors}"


@pytest.mark.usefixtures("frontend_errors")
def test_collapse_all_button_and_shortcut(page, tmp_path, frontend_errors):
    log = tmp_path / "collapse-all.log"
    log.write_text(
        "keep one\nhidden a\nkeep two\nhidden b\nkeep three\n",
        encoding="utf-8",
    )
    helpers.open_file_via_picker(page, str(log))
    helpers.wait_for_log_canvas(page)
    _add_filter_layer(page, "keep")
    page.wait_for_function(
        """() => document.querySelectorAll('[data-logviewer="true"] .log-row').length === 3""",
        timeout=15000,
    )

    # 无展开段时按钮禁用
    collapse_button = page.get_by_role("button", name="全部折叠隐藏段")
    expect(collapse_button).to_be_visible()
    expect(collapse_button).to_be_disabled()
    expect(collapse_button).to_have_attribute("title", "全部折叠隐藏段 (Ctrl + Alt + [)")

    # 展开两段
    for phys in ("0", "2"):
        page.locator(f'.log-row[data-physical-index="{phys}"] .log-fold-button').click()
    page.wait_for_function(
        """() => document.querySelectorAll('.log-row[data-log-context="true"]').length === 2""",
        timeout=10000,
    )
    expect(collapse_button).to_be_enabled()
    expect(page.get_by_test_id("status-line-counts")).to_have_text("3/5")
    expect(page.get_by_test_id("status-hidden-runs")).to_have_text("隐藏 2 段")

    # 点击按钮全部折叠
    collapse_button.click()
    page.wait_for_function(
        """() => document.querySelectorAll('.log-row[data-log-context="true"]').length === 0""",
        timeout=10000,
    )
    expect(collapse_button).to_be_disabled()
    expect(page.get_by_test_id("status-line-counts")).to_have_text("3/5")
    expect(page.get_by_test_id("status-hidden-runs")).to_have_text("隐藏 2 段")

    # 再次展开后使用快捷键全部折叠
    for phys in ("0", "2"):
        page.locator(f'.log-row[data-physical-index="{phys}"] .log-fold-button').click()
    page.wait_for_function(
        """() => document.querySelectorAll('.log-row[data-log-context="true"]').length === 2""",
        timeout=10000,
    )
    page.evaluate(
        """() => window.dispatchEvent(new KeyboardEvent('keydown', {
            key: '{', code: 'BracketLeft', ctrlKey: true, altKey: true, bubbles: true
        }))"""
    )
    page.wait_for_function(
        """() => document.querySelectorAll('.log-row[data-log-context="true"]').length === 0""",
        timeout=10000,
    )
    expect(collapse_button).to_be_disabled()
    assert not frontend_errors, f"前端出现错误: {frontend_errors}"


@pytest.mark.usefixtures("frontend_errors")
def test_all_hidden_shows_single_placeholder_and_expands(page, tmp_path, frontend_errors):
    log = tmp_path / "all-hidden.log"
    log.write_text("alpha\nbeta\ngamma\n", encoding="utf-8")
    helpers.open_file_via_picker(page, str(log))
    helpers.wait_for_log_canvas(page)
    _filter_by_search(page, "no-such-token")
    page.wait_for_function(
        """() => document.querySelectorAll('.log-fold-placeholder').length === 1""",
        timeout=15000,
    )
    expect(page.locator(".log-row")).to_have_count(0)
    expect(page.get_by_test_id("status-line-counts")).to_have_text("0/3")
    expect(page.get_by_test_id("status-hidden-runs")).to_have_text("隐藏 1 段")
    placeholder_text = page.locator(".log-fold-placeholder").inner_text()
    assert "⋯" in placeholder_text
    assert "行被过滤" not in placeholder_text

    page.locator(".log-fold-placeholder").click()
    page.wait_for_function(
        """() => document.querySelectorAll('.log-row[data-log-context="true"]').length === 3""",
        timeout=10000,
    )
    # 首条上下文行带折叠控制，可折叠回占位行
    first = page.locator('.log-row[data-physical-index="0"]')
    expect(first.locator(".log-fold-button")).to_have_attribute("aria-expanded", "true")
    first.locator(".log-fold-button").click()
    page.wait_for_function(
        """() => document.querySelectorAll('.log-fold-placeholder').length === 1""",
        timeout=10000,
    )
    assert not frontend_errors, f"前端出现错误: {frontend_errors}"

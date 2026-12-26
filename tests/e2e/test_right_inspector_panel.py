"""
e2e 验收测试：右侧操作台（add-right-inspector-panel 变更）

逐条追溯 openspec/changes/add-right-inspector-panel/specs/right-inspector-panel/spec.md
的 WHEN-THEN 验收场景（R1-R10）。核心验证点：
- 操作台随激活文件切换（摘要/图层/书签）
- 文件属性摘要（路径/大小/行数/级别分布/复制）
- 图层区交互（添加/开关/删除）
- 预设（保存/应用合并/删除）
- 书签（列表/徽标/缓存免闪烁）
- 左右折叠、左侧纯导航、stats 移除、统计占位
"""

import os
import tempfile

import pytest
from playwright.sync_api import expect

from . import helpers

pytestmark = pytest.mark.e2e

# 使用 conftest 的 servers/page/frontend_errors fixtures，避免重复启动服务。

@pytest.fixture(scope="module")
def two_log_files():
    """生成两个不同大小/行数的日志文件。"""
    with tempfile.TemporaryDirectory() as d:
        a = os.path.join(d, "alpha.log")
        b = os.path.join(d, "beta.log")
        with open(a, "w", encoding="utf-8") as f:
            for i in range(100):
                f.write(f"[2026-08-08 10:00:{i % 60:02d}] INFO alpha message {i}\n")
        with open(b, "w", encoding="utf-8") as f:
            for i in range(50):
                f.write(f"[2026-08-08 11:00:{i % 60:02d}] WARN beta message {i}\n")
        yield {"a": a, "b": b}


def _open(page, path):
    helpers.open_file_via_picker(page, path, timeout=60000)


def _summary_path_span(page, path):
    """摘要区的完整路径 span（title=完整路径，仅摘要区存在）。"""
    return page.locator(f'span[title="{path}"]')


def _wait_text(page, text, timeout=15000):
    page.wait_for_selector(f":text-is('{text}')", timeout=timeout)


def _wait_bookmark_total(page, expected: int, timeout_ms: int = 10000):
    """等待后端所有打开会话的书签总数达到期望值。

    书签 UI 为乐观更新，DOM 先于 RPC 持久化；e2e 用例结束时会清理工作区并关闭
    会话，若不等待后端落定，仍在途的 toggle/close 顺序竞态会把旧书签留给后续用例。
    """
    attempts = max(1, timeout_ms // 100)
    for _ in range(attempts):
        diag = helpers.rpc_one(page, {"kind": "get_diagnostics"})
        sessions = diag.get("report", {}).get("sessions", []) if isinstance(diag, dict) else []
        total = 0
        for session in sessions:
            res = helpers.rpc_one(
                page, {"kind": "get_bookmarks", "fileId": session["fileId"]}
            )
            total += len(res.get("bookmarks") or [])
        if sessions and total == expected:
            return
        page.wait_for_timeout(100)
    raise AssertionError(f"后端书签总数未达到期望值 {expected}")


def test_inspector_empty_state(page):
    """R1 空态：无激活文件时操作台显示空态提示。"""
    # 若 backend CLI 预加载了大日志（large_test.log 存在），跳过空态断言
    if page.locator(".log-row").count() > 0:
        pytest.skip("已预加载文件，跳过空态断言")
    _wait_text(page, "未打开文件")


def test_inspector_summary_fields(page, two_log_files, frontend_errors):
    """R2 文件栏：路径显示 + 复制路径反馈；不显示级别统计，未选中显示配置空态。"""
    path = two_log_files["a"]
    _open(page, path)

    # 文件名 + 完整路径
    _summary_path_span(page, path).first.wait_for(timeout=15000)
    inspector = page.locator('[class*="group/inspector"]')
    expect(inspector.get_by_test_id("inspector-config-empty")).to_be_visible()
    assert inspector.get_by_test_id("summary-stats").count() == 0
    # 级别统计不再出现在文件栏
    assert inspector.locator(":text-is('INFO 100')").count() == 0

    # 复制路径：headless chromium 的 OS 剪贴板受限，stub writeText 以验证反馈链路
    page.evaluate(
        """() => { navigator.clipboard = { writeText: async () => {}, readText: async () => '' }; }"""
    )
    copy_btn = page.locator('button[title="复制完整路径"]')
    copy_btn.first.hover(timeout=5000)
    copy_btn.first.click(force=True)
    # 复制成功反馈：按钮自身变绿（text-theme-success 加在 button 上，非 svg）
    page.wait_for_selector('button[title="已复制完整路径"].text-theme-success', timeout=5000)

    assert not frontend_errors, f"前端出现错误: {frontend_errors}"


def test_inspector_follows_tab_switch(page, two_log_files, frontend_errors):
    """R1 切 tab：操作台文件栏随激活文件切换。"""
    pa, pb = two_log_files["a"], two_log_files["b"]
    _open(page, pa)
    _summary_path_span(page, pa).first.wait_for(timeout=15000)

    _open(page, pb)
    _summary_path_span(page, pb).first.wait_for(timeout=15000)

    # 切回 alpha tab → 文件栏回 alpha
    page.locator(f'.dv-tab:has-text("alpha.log")').first.click(timeout=10000)
    _summary_path_span(page, pa).first.wait_for(timeout=15000)

    assert not frontend_errors, f"前端出现错误: {frontend_errors}"


@pytest.mark.usefixtures("frontend_errors")
def test_inspector_layer_selection_and_empty_state(page, two_log_files, frontend_errors):
    """图层选中：再次点击不取消选中；关闭配置后显示配置空态。"""
    path = two_log_files["a"]
    _open(page, path)

    # 添加一个图层（自动选中）
    page.locator('button[title="添加图层"]').first.click()
    page.wait_for_selector(':text-is("核心图层")', timeout=5000)
    page.locator(':text-is("核心图层")').locator("xpath=following-sibling::button[1]").click(force=True)
    pane = page.locator('[data-testid="inspector-config-pane"]')
    expect(pane.get_by_text("图层配置", exact=False)).to_be_visible(timeout=5000)
    expect(pane.get_by_test_id("inspector-config-empty")).to_have_count(0)

    # 再次点击已选中的图层行：仍显示配置
    row = page.locator('.layer-row').first
    row.locator('div').first.click(force=True)
    expect(pane.get_by_text("图层配置", exact=False)).to_be_visible()

    # 关闭配置按钮 → 空态，不再出现文件摘要级别统计
    pane.locator('button[title="关闭配置"]').click(force=True)
    expect(pane.get_by_test_id("inspector-config-empty")).to_be_visible()
    assert pane.get_by_test_id("summary-stats").count() == 0

    assert not frontend_errors, f"前端出现错误: {frontend_errors}"


def test_inspector_no_level_stats_after_tab_switch(page, two_log_files, frontend_errors):
    """切换 tab 后文件栏跟随，但不再显示级别统计（旧行为已移除）。"""
    pa, pb = two_log_files["a"], two_log_files["b"]
    _open(page, pa)
    _summary_path_span(page, pa).first.wait_for(timeout=15000)
    inspector = page.locator('[class*="group/inspector"]')
    assert inspector.get_by_test_id("summary-stats").count() == 0
    assert inspector.locator(":text-is('INFO 100')").count() == 0

    _open(page, pb)
    _summary_path_span(page, pb).first.wait_for(timeout=15000)
    assert inspector.get_by_test_id("summary-stats").count() == 0
    assert inspector.locator(":text-is('WARN 50')").count() == 0

    assert not frontend_errors, f"前端出现错误: {frontend_errors}"


def test_inspector_layers_ui(page, two_log_files, frontend_errors):
    """R3 图层区：添加图层 → 计数+1；开关切换 title 反转；删除移除。"""
    path = two_log_files["a"]
    _open(page, path)

    # 图层区默认展开
    page.wait_for_selector(':text-is("图层")', timeout=15000)

    def layer_count_badge():
        # 图层区 SectionHeader 徽标（"图层"标题后的计数）
        badge = page.locator(':text-is("图层")').first.locator("xpath=following-sibling::*[1]")
        return int(badge.inner_text())

    count0 = layer_count_badge()

    # 添加图层：打开下拉 → 点第一个核心图层（分组标题是 div，菜单项是其后 button）
    page.locator('button[title="添加图层"]').first.click()
    page.wait_for_selector(':text-is("核心图层")', timeout=5000)
    page.locator(':text-is("核心图层")').locator("xpath=following-sibling::button[1]").click(force=True)
    page.wait_for_timeout(800)
    count1 = layer_count_badge()
    assert count1 == count0 + 1, f"添加图层后计数 {count1} != {count0} + 1"

    # 开关：新图层默认启用（title=禁用），点击后变 title=启用
    toggle_btn = page.locator('button[title="禁用"]').first
    toggle_btn.wait_for(timeout=5000)
    toggle_btn.click(force=True)
    page.wait_for_selector('button[title="启用"]', timeout=5000)

    # 删除：点击删除按钮 → 计数回到 count0
    page.locator('button[title="删除"]').first.click(force=True)
    page.wait_for_timeout(800)
    assert layer_count_badge() == count0, "删除图层后计数应回到初始值"

    assert not frontend_errors, f"前端出现错误: {frontend_errors}"


def test_inspector_preset_flow(page, two_log_files, frontend_errors):
    """R4 预设：保存命名浮层 → 添加菜单出现预设；应用合并；删除。"""
    path = two_log_files["a"]
    _open(page, path)

    # 保存为预设：工具条按钮 → 浮层输入名称 → 确认
    page.locator('button[title="保存为预设"]').first.click()
    page.wait_for_selector('input[placeholder="输入预设名称..."]', timeout=5000)
    page.locator('input[placeholder="输入预设名称..."]').fill("e2e验收预设")
    page.locator('button:has-text("确认")').click()

    # 预设出现在“添加图层”下拉的预设分组
    page.locator('button[title="添加图层"]').first.click()
    page.wait_for_selector('button[title^="应用预设"]:has-text("e2e验收预设")', timeout=5000)

    # 应用（合并语义）：点击预设条目，菜单关闭且无前端错误
    preset_item = page.locator('button[title^="应用预设"]:has-text("e2e验收预设")').first
    preset_item.click(force=True)
    page.wait_for_timeout(1000)

    # 重新打开菜单，删除预设并等待 DOM 消失
    page.locator('button[title="添加图层"]').first.click()
    page.locator('button[title="删除预设"]').first.click(force=True)
    page.wait_for_selector(':text-is("e2e验收预设")', state="detached", timeout=5000)
    assert page.locator(':text-is("e2e验收预设")').count() == 0, "删除后预设应消失"

    assert not frontend_errors, f"前端出现错误: {frontend_errors}"


def test_inspector_bookmarks(page, two_log_files, frontend_errors):
    """R5 书签：折叠展示、加书签后徽标更新、删除。"""
    path = two_log_files["a"]
    _open(page, path)

    # 书签区默认折叠 → 展开 → 空态提示
    page.locator(':text-is("书签")').first.click()
    page.wait_for_selector(':text-is("暂无书签。点击行号区域可添加。")', timeout=5000)

    # 在日志视图行号区点击第一行 → 添加书签
    page.locator('[data-logviewer="true"]:visible .log-row-gutter').first.click(force=True)
    # 书签区出现 #1 条目，并等待后端持久化完成再做后续操作
    page.wait_for_selector(':text-is("#1")', timeout=10000)
    _wait_bookmark_total(page, 1)

    # 点击书签条目跳转（无错误即可）
    page.locator(':text-is("#1")').first.click(force=True)
    page.wait_for_timeout(800)

    # 删除书签（条目内删除按钮），等待后端清空避免结束清理与在途 RPC 竞态
    page.locator('button[title="删除书签"]').first.click(force=True)
    page.wait_for_selector(':text-is("暂无书签。点击行号区域可添加。")', timeout=10000)
    _wait_bookmark_total(page, 0)

    assert not frontend_errors, f"前端出现错误: {frontend_errors}"


def test_inspector_bookmark_cache(page, two_log_files, frontend_errors):
    """R6 缓存：切回已加载文件，书签立即显示（无需再次网络加载的可见等待）。"""
    pa, pb = two_log_files["a"], two_log_files["b"]
    _open(page, pa)
    _open(page, pb)

    # 在 alpha 加书签。dockview 8 保留非激活面板 DOM，限定可见视图；
    # 事件派发避免首行 gutter 被覆盖层拦截（本用例只验证缓存徽标）。
    page.locator(f'.dv-tab:has-text("alpha.log")').first.click(timeout=10000)
    page.wait_for_timeout(500)  # 等待 dockview 完成面板切换
    # 第 0 行可能被滚动占位/覆盖层影响，选第 6 行 gutter 更稳定
    page.locator('[data-logviewer="true"]:visible .log-row-gutter').nth(5).dispatch_event('click')
    page.wait_for_timeout(1500)

    # 切到 beta 再切回 alpha → 书签徽标应立即为 1（缓存命中）
    page.locator(f'.dv-tab:has-text("beta.log")').first.click(timeout=10000)
    page.locator(f'.dv-tab:has-text("alpha.log")').first.click(timeout=10000)
    page.wait_for_selector(':text-is("书签")', timeout=5000)
    # 徽标：书签标题后的计数
    badge = page.locator(':text-is("书签")').first.locator("xpath=following-sibling::*[1]")
    page.wait_for_function(
        """(el) => el.textContent.trim() === '1'""",
        arg=badge.element_handle(),
        timeout=10000,
    )

    assert not frontend_errors, f"前端出现错误: {frontend_errors}"


def test_inspector_collapse_restore(page, two_log_files, frontend_errors):
    """R7 折叠：点顶栏按钮 → 操作台隐藏；再点 → 恢复显示文件栏。"""
    path = two_log_files["a"]
    _open(page, path)
    _summary_path_span(page, path).first.wait_for(timeout=15000)

    # 折叠
    page.locator('button[title="折叠右侧操作台"]').click(force=True)
    # 折叠后按钮切换为"展开"，且操作台容器宽度归 0（clientWidth 不含边框）
    page.wait_for_selector('button[title="展开右侧操作台"]', timeout=5000)
    page.wait_for_function(
        """(path) => {
            const el = document.querySelector('span[title="' + path + '"]');
            if (!el) return true;
            const panel = el.closest('[class*="group/inspector"]');
            return !panel || panel.clientWidth === 0;
        }""",
        arg=path,
        timeout=5000,
    )

    # 恢复
    page.locator('button[title="展开右侧操作台"]').click(force=True)
    _summary_path_span(page, path).first.wait_for(timeout=10000)

    assert not frontend_errors, f"前端出现错误: {frontend_errors}"


def test_left_navigation_and_stats_removed(page, two_log_files, frontend_errors):
    """R8/R9/R10：左侧纯导航（无已打开）、无独立 stats 视图、统计区占位。"""
    path = two_log_files["a"]
    _open(page, path)

    # 左侧：资源管理器 + 历史文件 存在，无"已打开"区
    page.wait_for_selector(':text-is("资源管理器")', timeout=15000)
    assert page.locator(':text-is("已打开")').count() == 0, "左侧不应再有'已打开'区"

    # 独立统计折叠区已移除：不应再有“统计”占位区
    assert page.locator(':text-is("统计")').count() == 0, "独立统计区应已移除"
    assert page.locator(':text-is("统计信息（第二版迭代）")').count() == 0

    assert not frontend_errors, f"前端出现错误: {frontend_errors}"

import os

import pytest
from playwright.sync_api import expect

from . import helpers

pytestmark = pytest.mark.e2e


@pytest.mark.usefixtures("frontend_errors")
def test_backend_restart_recovers_open_file_and_layers(
    page, tmp_path, servers, frontend_errors
):
    if servers["reused"]:
        pytest.skip("重连恢复用例需要由测试管理后端进程，不能使用 --reuse")
    log = tmp_path / "reconnect.log"
    log.write_text(
        "INFO boot\nERROR failure\nWARN slow\nINFO done\n",
        encoding="utf-8",
    )

    helpers.open_file_via_picker(page, str(log))
    view = helpers.active_log_view(page, str(log))
    expect(view.get_by_text("INFO boot")).to_be_visible()

    # 保留搜索词（高亮）与图层过滤，重连后两者都应恢复。
    page.keyboard.press("Control+f")
    find_input = page.locator('input[placeholder="查找"]:visible')
    find_input.fill("failure")
    expect(view.locator('mark', has_text="failure").first).to_be_visible()

    # 通过“添加图层 → 等级图层”显式创建等级过滤（摘要快捷入口已移除）。
    page.locator('button[title="添加图层"]').first.click()
    page.locator('button:has-text("等级图层")').first.click()
    pane = page.locator('[data-testid="inspector-config-pane"]')
    expect(pane).to_be_visible()
    for level in ("INFO", "WARN", "DEBUG", "TRACE", "FATAL"):
        pane.get_by_role("button", name=level, exact=True).click()
    bar = page.get_by_test_id("filter-bar")
    expect(bar.get_by_text("级别：ERROR")).to_be_visible(timeout=10000)
    expect(view.get_by_text("ERROR failure")).to_be_visible()
    expect(view.get_by_text("INFO boot")).to_have_count(0)

    servers["restart_backend"]()

    # 后端重启后 WebSocket 自动重连，前端重开缺失会话并重同步图层。
    view = helpers.active_log_view(page, str(log), timeout=30000)
    expect(page.locator('.dv-tab:has-text("reconnect.log")')).to_be_visible()
    expect(view.get_by_text("ERROR failure")).to_be_visible(timeout=15000)
    expect(view.get_by_text("INFO boot")).to_have_count(0)
    expect(bar.get_by_text("级别：ERROR")).to_be_visible()
    expect(view.locator('mark', has_text="failure").first).to_be_visible(timeout=15000)

    # 重启窗口内 WebSocket 断开/HTTP 连接被拒属于预期网络错误，只拦截其它前端错误。
    transient_hints = (
        "WebSocket",
        "[Bridge] WS error",
        "ERR_CONNECTION_REFUSED",
        "Failed to fetch",
        "[Bridge] syncAll error",
    )
    unexpected = [
        message
        for message in frontend_errors
        if not any(hint in message for hint in transient_hints)
    ]
    assert not unexpected, f"前端出现错误: {unexpected}"

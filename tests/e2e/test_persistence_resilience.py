"""持久化脏数据回归：旧版/损坏的 localStorage 不得让整页黑屏。

浏览器 e2e 默认使用干净 profile，无法覆盖跨会话格式问题；本用例在页面加载前
预置旧版搜索历史字符串、非数组预设与非法历史条数设置，刷新后验证应用可恢复。
"""

import pytest
from playwright.sync_api import expect

pytestmark = pytest.mark.e2e

DIRTY_STATE = """
localStorage.setItem('loglayer_search_history', JSON.stringify(['ERROR', 'WARN']));
localStorage.setItem('loglayer_presets', JSON.stringify({ broken: true }));
localStorage.setItem('loglayer_settings', JSON.stringify({ searchHistoryLimit: 'abc' }));
"""


@pytest.mark.usefixtures("frontend_errors")
def test_corrupt_persisted_state_recovers_without_blank_page(page, frontend_errors):
    page.add_init_script(DIRTY_STATE)
    page.reload(wait_until="domcontentloaded")

    # Given: 应用在脏 localStorage 上重新加载
    search_button = page.get_by_role("button", name="搜索", exact=True)
    expect(search_button).to_be_visible(timeout=30000)
    search_button.click()

    search_input = page.get_by_placeholder("搜索日志...")
    expect(search_input).to_be_visible()
    page.wait_for_timeout(300)
    search_input.evaluate("el => { el.blur(); el.focus(); }")

    # Then: 历史下拉可打开，旧版字符串已迁移为对象
    expect(page.get_by_text("搜索历史")).to_be_visible()
    history = page.evaluate("JSON.parse(localStorage.getItem('loglayer_search_history'))")
    assert isinstance(history, list) and history, history
    assert isinstance(history[0], dict), history
    assert history[0]["config"]["regex"] is False, history

    # Then: 非数组预设回退为默认预设数组
    presets = page.evaluate("JSON.parse(localStorage.getItem('loglayer_presets'))")
    assert isinstance(presets, list), presets
    assert any(item.get("id") == "system-default-preset" for item in presets), presets

    assert not frontend_errors, f"前端出现错误: {frontend_errors}"

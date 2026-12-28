"""
自研组件浅色主题与交互验收（Playwright）。

追溯 spec:
- layer-widgets → 浅色主题图层列表/配置表单/取色器
- log-overlays → 书签浮层、跳转行、JSON 树浅色主题
- file-tree-navigation → 文件树主题与右键菜单
"""

import os
import tempfile

import pytest

from . import helpers

pytestmark = pytest.mark.e2e


@pytest.fixture()
def widget_log():
    with tempfile.TemporaryDirectory() as d:
        path = os.path.join(d, "custom_widgets.log")
        with open(path, "w", encoding="utf-8") as f:
            f.write('{"level":"INFO","message":"hello","context":{"id":1}}\n')
            for i in range(80):
                f.write(f"line {i} ERROR custom widget target\n")
        yield path


def _open_log(page, path):
    helpers.open_file_via_picker(page, path, timeout=120000)
    page.wait_for_selector(".log-row:visible", timeout=60000)


def _switch_light_theme(page):
    page.keyboard.press("Control+,")
    page.get_by_test_id("settings-panel").wait_for(state="visible", timeout=5000)
    page.get_by_role("button", name="外观").click()
    page.get_by_role("button", name="浅色").click()
    page.get_by_test_id("settings-panel").get_by_role("button", name="保存").click()
    page.wait_for_function(
        "() => document.documentElement.getAttribute('data-theme') === 'light'"
    )
    page.wait_for_timeout(300)  # 等待 color transition 完成


def _assert_light_background(locator, label):
    color = locator.evaluate("(el) => getComputedStyle(el).backgroundColor")
    nums = [int(n) for n in color.replace("rgba(", "").replace("rgb(", "").replace(")", "").split(",")[:3]]
    assert all(n > 180 for n in nums), f"{label} 应为浅色背景，实际 {color}"


@pytest.mark.usefixtures("frontend_errors")
def test_light_theme_layer_widgets_and_overlays(page, widget_log, frontend_errors):
    _open_log(page, widget_log)
    _switch_light_theme(page)

    # 添加一个图层并选中，检查图层行与配置表单
    page.locator('button[title="添加图层"]').first.click()
    page.get_by_text("核心图层", exact=True).wait_for(state="visible", timeout=5000)
    page.get_by_role("menuitem", name="高亮图层").click()
    layer_row = page.locator(".layer-row").first
    layer_row.wait_for(state="visible", timeout=10000)
    _assert_light_background(layer_row, "图层行")

    hex_input = page.get_by_label("颜色 HEX 值")
    hex_input.wait_for(state="visible", timeout=5000)
    _assert_light_background(hex_input, "颜色输入框")

    # 书签注释浮层
    gutter = page.locator(".log-row-gutter").first
    gutter.click(force=True)
    page.wait_for_function(
        "() => document.querySelector('.gutter-star')?.textContent.trim() === '●'",
        timeout=5000,
    )
    gutter.click(force=True)
    popover = page.get_by_test_id("bookmark-popover")
    popover.wait_for(state="visible", timeout=5000)
    _assert_light_background(popover, "书签注释浮层")
    page.keyboard.press("Escape")

    # 跳转到行
    page.keyboard.press("Control+g")
    goto_panel = page.get_by_test_id("goto-line-widget").locator("div").first
    goto_panel.wait_for(state="visible", timeout=5000)
    _assert_light_background(goto_panel, "跳转行控件")
    page.keyboard.press("Escape")

    # JSON 展开
    json_line = page.locator(".log-row").first
    json_line.click(button="right")
    page.get_by_text("展开 JSON", exact=True).click()
    json_tree = page.get_by_role("tree", name="JSON 树")
    json_tree.wait_for(state="visible", timeout=5000)
    _assert_light_background(json_tree, "JSON 树")

    assert not frontend_errors, f"前端出现错误: {frontend_errors}"


_PICKER_CONTRAST_JS = """(selector) => {
  const parse = (value) => {
    const match = String(value || '').match(/rgba?\\(([^)]+)\\)/);
    if (!match) return null;
    const parts = match[1].split(',').map((item) => parseFloat(item.trim()));
    return { r: parts[0], g: parts[1], b: parts[2], a: parts.length > 3 ? parts[3] : 1 };
  };
  const blend = (top, bottom) => ({
    r: top.r * top.a + bottom.r * (1 - top.a),
    g: top.g * top.a + bottom.g * (1 - top.a),
    b: top.b * top.a + bottom.b * (1 - top.a),
    a: 1,
  });
  const backgroundOf = (element) => {
    const layers = [];
    let current = element;
    while (current) {
      const color = parse(getComputedStyle(current).backgroundColor);
      if (color && color.a > 0) layers.push(color);
      current = current.parentElement;
    }
    let result = { r: 255, g: 255, b: 255, a: 1 };
    for (let index = layers.length - 1; index >= 0; index -= 1) {
      result = blend(layers[index], result);
    }
    return result;
  };
  const luminance = (color) => {
    const channels = [color.r, color.g, color.b].map((channel) => {
      const value = channel / 255;
      return value <= 0.03928 ? value / 12.92 : Math.pow((value + 0.055) / 1.055, 2.4);
    });
    return 0.2126 * channels[0] + 0.7152 * channels[1] + 0.0722 * channels[2];
  };
  const contrast = (foreground, background) => {
    const left = luminance(foreground);
    const right = luminance(background);
    return (Math.max(left, right) + 0.05) / (Math.min(left, right) + 0.05);
  };
  const ratioOf = (element, pseudo) => {
    const style = getComputedStyle(element, pseudo || null);
    const foreground = parse(style.color);
    if (!foreground) return null;
    return Number(contrast(foreground, backgroundOf(element)).toFixed(2));
  };
  const ratios = {};
  const input = document.querySelector('.rpp-input');
  if (input) {
    ratios['input'] = ratioOf(input);
    ratios['input-placeholder'] = ratioOf(input, '::placeholder');
    ratios['input-bg'] = ratioOf(input);
  }
  const command = document.querySelector('.remote-path-picker-command');
  if (command) {
    const style = getComputedStyle(command);
    const fg = parse(style.color);
    ratios['command'] = fg ? Number(contrast(fg, backgroundOf(command)).toFixed(2)) : null;
  }
  document.querySelectorAll('.rpp-breadcrumb-item').forEach((element, index) => {
    ratios[`breadcrumb-${index}`] = ratioOf(element);
  });
  const primary = document.querySelector('.rpp-btn-primary');
  if (primary) ratios['primary-button'] = ratioOf(primary);
  document.querySelectorAll('.rpp-item').forEach((item, index) => {
    ['name', 'path', 'size'].forEach((part) => {
      const child = item.querySelector(`.rpp-item-${part}`);
      if (child) ratios[`item-${index}-${part}`] = ratioOf(child);
    });
  });
  return ratios;
}"""


def _assert_picker_contrast(page, folder: str, name: str, label: str) -> None:
    page.locator(".rpp-input").first.fill(folder.replace("\\", "/") + "/")
    page.locator(f'.rpp-item:has-text("{name}")').first.wait_for(state="visible", timeout=15000)
    ratios = page.evaluate(_PICKER_CONTRAST_JS)
    assert ratios, f"{label} 未采集到 RemotePathPicker 对比度数据"
    low = {key: value for key, value in ratios.items() if value is not None and value < 4.5}
    assert not low, f"{label} RemotePathPicker 文本对比度低于 WCAG AA 4.5: {low} (all={ratios})"


@pytest.mark.usefixtures("frontend_errors")
def test_remote_path_picker_contrast_dark_and_light(page, widget_log, frontend_errors):
    folder = os.path.dirname(widget_log)
    name = os.path.basename(widget_log)

    page.locator('button:has-text("浏览并打开")').first.click(timeout=10000)
    page.wait_for_selector(".rpp-input", timeout=10000)
    _assert_picker_contrast(page, folder, name, "深色主题")
    page.keyboard.press("Escape")
    page.wait_for_selector(".rpp-input", state="detached", timeout=5000)

    _switch_light_theme(page)
    page.locator('button:has-text("浏览并打开")').first.click(timeout=10000)
    page.wait_for_selector(".rpp-input", timeout=10000)
    _assert_picker_contrast(page, folder, name, "浅色主题")
    page.keyboard.press("Escape")
    page.wait_for_selector(".rpp-input", state="detached", timeout=5000)

    assert not frontend_errors, f"前端出现错误: {frontend_errors}"


@pytest.mark.usefixtures("frontend_errors")
def test_search_results_highlight_and_jump(page, widget_log, frontend_errors):
    _open_log(page, widget_log)

    page.get_by_role("button", name="搜索", exact=True).click()
    search_input = page.get_by_placeholder("搜索日志...")
    search_input.fill("ERROR")

    result = page.locator('[title^="跳转到第"]').first
    result.wait_for(state="visible", timeout=30000)
    assert result.locator("span[style*='background-color']").count() > 0, "结果行应高亮命中文本"

    result.click()
    page.wait_for_function(
        "() => document.querySelector('[data-log-index]') !== null",
        timeout=5000,
    )
    assert not frontend_errors, f"前端出现错误: {frontend_errors}"


@pytest.mark.usefixtures("frontend_errors")
def test_file_tree_context_menu_and_light_text(page, widget_log, frontend_errors):
    folder = os.path.dirname(widget_log)
    name = os.path.basename(widget_log)

    page.locator('button:has-text("浏览并打开")').first.click(timeout=10000)
    page.wait_for_selector(".rpp-input", timeout=10000)
    page.locator(".rpp-input").first.fill(folder.replace("\\", "/") + "/")
    page.get_by_text(name, exact=True).wait_for(state="visible", timeout=15000)
    page.get_by_role("button", name="选择此文件夹").click()
    page.get_by_text("资源管理器", exact=True).wait_for(state="visible", timeout=10000)

    _switch_light_theme(page)
    row = page.get_by_role("treeitem", name=name).first
    row.wait_for(state="visible", timeout=15000)

    color = row.evaluate("(el) => getComputedStyle(el).color")
    nums = [int(n) for n in color.replace("rgba(", "").replace("rgb(", "").replace(")", "").split(",")[:3]]
    assert all(n < 120 for n in nums), f"文件树文字应为深色，实际 {color}"

    row.click(button="right")
    page.get_by_text("复制路径", exact=True).click()
    page.get_by_text("已复制文件路径").first.wait_for(state="visible", timeout=5000)
    copied = page.evaluate("() => navigator.clipboard.readText()")
    assert copied == widget_log

    assert not frontend_errors, f"前端出现错误: {frontend_errors}"

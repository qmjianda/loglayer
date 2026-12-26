"""
大文件滚动几何/滚动条人体工程学回归（heavy）。

覆盖：
1. 滚轮滚到底：最后一行完整可见，底部保留约半屏留白，scrollHeight 不被内容层撑大；
2. 拖动自绘滚动条到底：与滚轮到达相同边界，底部留白稳定、无过滚空白；
3. 22.9M 行下滑块最小高度 >= 44px；
4. Overview Ruler 与纵向滚动条分列不重叠；原生纵向滚动条隐藏（不重复显示）。
"""

import pytest

from . import helpers

pytestmark = [pytest.mark.e2e, pytest.mark.heavy]

LAYOUT_JS = """() => {
  const sc = document.querySelector('[data-logviewer]');
  const ruler = document.querySelector('[data-log-ruler]');
  const track = document.querySelector('[data-log-scrollbar="vertical"]');
  const thumb = document.querySelector('[data-log-scrollbar-thumb="true"]');
  const rect = (el) => {
    if (!el) return null;
    const r = el.getBoundingClientRect();
    return { left: r.left, right: r.right, top: r.top, bottom: r.bottom, width: r.width, height: r.height };
  };
  return {
    scroller: rect(sc),
    ruler: rect(ruler),
    track: rect(track),
    thumb: rect(thumb),
    clientHeight: sc.clientHeight,
    clientWidth: sc.clientWidth,
    offsetWidth: sc.offsetWidth,
    scrollHeight: sc.scrollHeight,
    scrollTop: sc.scrollTop,
    scrollWidth: sc.scrollWidth,
    maxScroll: sc.scrollHeight - sc.clientHeight,
  };
}"""

BOTTOM_JS = """(lastIndex) => {
  const sc = document.querySelector('[data-logviewer]');
  const row = sc.querySelector(`.log-row[data-log-index="${lastIndex}"]`);
  if (!row) {
    return { found: false, scrollTop: sc.scrollTop, scrollHeight: sc.scrollHeight, clientHeight: sc.clientHeight };
  }
  const sr = sc.getBoundingClientRect();
  const rr = row.getBoundingClientRect();
  const contentTop = sr.top;
  const contentBottom = sr.top + sc.clientHeight;
  return {
    found: true,
    scrollTop: sc.scrollTop,
    scrollHeight: sc.scrollHeight,
    clientHeight: sc.clientHeight,
    contentTop,
    contentBottom,
    rowTop: rr.top,
    rowBottom: rr.bottom,
    blankBelow: contentBottom - rr.bottom,
  };
}"""


@pytest.mark.usefixtures("frontend_errors")
def test_large_file_scroll_geometry_and_scrollbar(
    page, large_log_path, large_log_lines, frontend_errors
):
    # 强制出现横向滚动条，覆盖纵横滚动条共存布局
    page.set_viewport_size({"width": 1100, "height": 800})
    helpers.open_file_via_picker(page, large_log_path, timeout=120000)
    page.wait_for_selector(".log-row:visible", timeout=60000)
    page.wait_for_selector('[data-log-scrollbar="vertical"]', timeout=30000)

    last_index = large_log_lines - 1
    layout = page.evaluate(LAYOUT_JS)
    assert layout["scroller"] and layout["track"] and layout["thumb"], layout
    # 默认无图层/书签标记时不渲染空 Overview Ruler，避免与滚动条并列成两个进度条
    assert layout["ruler"] is None, f"无标记时不应显示空 Ruler: {layout['ruler']}"
    assert layout["offsetWidth"] - layout["clientWidth"] == 0, (
        f"Chromium 应隐藏原生纵向滚动条，避免与自绘滚动条重复: {layout}"
    )
    assert layout["scrollHeight"] < 30_100_000, f"虚拟滚动高度异常: {layout['scrollHeight']}"

    # 滑块长度 >= 44px
    assert layout["thumb"]["height"] >= 44, f"大文件滑块过短: {layout['thumb']}"

    # 若有 Ruler，必须与滚动条分列不重叠
    if layout["ruler"] is not None:
        assert layout["ruler"]["right"] <= layout["track"]["left"] + 0.5, (
            f"Ruler 与滚动条重叠: ruler={layout['ruler']} track={layout['track']}"
        )
    assert layout["thumb"]["height"] <= layout["track"]["height"], layout

    # 横向滚动时行号 gutter 保持 sticky 固定在滚动容器左侧（overflow: clip 不建立新滚动容器）
    horizontal = page.evaluate(
        """() => {
          const sc = document.querySelector('[data-logviewer]');
          const gutter = sc.querySelector('.log-row-gutter');
          const before = gutter.getBoundingClientRect().left;
          const scLeft = sc.getBoundingClientRect().left;
          sc.scrollLeft = 40;
          const after = gutter.getBoundingClientRect().left;
          sc.scrollLeft = 0;
          return { before, after, scLeft, scrollWidth: sc.scrollWidth, clientWidth: sc.clientWidth };
        }"""
    )
    assert horizontal["scrollWidth"] > horizontal["clientWidth"], horizontal
    assert abs(horizontal["before"] - horizontal["scLeft"]) <= 1, horizontal
    assert abs(horizontal["after"] - horizontal["scLeft"]) <= 1, (
        f"横向滚动时行号 gutter 未固定: {horizontal}"
    )

    initial_scroll_height = layout["scrollHeight"]

    # 先靠近底部，再用真实滚轮事件滚到底（单次大 delta 覆盖长距离）
    page.evaluate(
        """() => {
          const sc = document.querySelector('[data-logviewer]');
          sc.scrollTop = sc.scrollHeight - sc.clientHeight - 5000;
          sc.dispatchEvent(new Event('scroll'));
        }"""
    )
    page.wait_for_timeout(300)
    scroller = layout["scroller"]
    page.mouse.move(
        (scroller["left"] + scroller["right"]) / 2,
        (scroller["top"] + scroller["bottom"]) / 2,
    )
    for _ in range(4):
        page.mouse.wheel(0, 1_000_000)
        page.wait_for_timeout(150)
    page.wait_for_timeout(500)

    wheel_bottom = page.evaluate(BOTTOM_JS, last_index)
    assert wheel_bottom["found"], "滚轮到底后应渲染最后一行"
    assert abs(wheel_bottom["scrollTop"] - (wheel_bottom["scrollHeight"] - wheel_bottom["clientHeight"])) <= 3, (
        f"滚轮未到达底部: {wheel_bottom}"
    )
    assert wheel_bottom["rowTop"] >= wheel_bottom["contentTop"] - 1, wheel_bottom
    assert wheel_bottom["rowBottom"] <= wheel_bottom["contentBottom"] + 0.5, (
        f"底部最后一行被裁切: {wheel_bottom}"
    )
    expected_blank = wheel_bottom["clientHeight"] * 0.5
    assert abs(wheel_bottom["blankBelow"] - expected_blank) <= 6, (
        f"底部留白应约半屏({expected_blank}px): {wheel_bottom}"
    )
    assert abs(wheel_bottom["scrollHeight"] - initial_scroll_height) <= 4, (
        f"内容层不应撑大 scrollHeight: {initial_scroll_height} -> {wheel_bottom['scrollHeight']}"
    )

    # 重载/回到顶部后用真实鼠标拖动自绘滑块到底，应与滚轮到达同一边界
    page.evaluate(
        """() => {
          const sc = document.querySelector('[data-logviewer]');
          sc.scrollTop = 0;
          sc.dispatchEvent(new Event('scroll'));
        }"""
    )
    page.wait_for_timeout(500)
    thumb_before = page.evaluate(LAYOUT_JS)["thumb"]
    track = page.evaluate(LAYOUT_JS)["track"]
    start_x = (thumb_before["left"] + thumb_before["right"]) / 2
    start_y = thumb_before["top"] + thumb_before["height"] / 2
    end_y = track["bottom"] - thumb_before["height"] / 2
    page.mouse.move(start_x, start_y)
    page.mouse.down()
    page.mouse.move(start_x, start_y + 80, steps=5)
    page.mouse.move(start_x, end_y, steps=10)
    page.mouse.up()
    page.wait_for_timeout(600)

    drag_bottom = page.evaluate(BOTTOM_JS, last_index)
    assert drag_bottom["found"], "拖动到底后应渲染最后一行"
    assert abs(drag_bottom["scrollTop"] - wheel_bottom["scrollTop"]) <= 3, (
        f"拖动与滚轮底界不一致: wheel={wheel_bottom['scrollTop']} drag={drag_bottom['scrollTop']}"
    )
    assert drag_bottom["rowBottom"] <= drag_bottom["contentBottom"] + 0.5, drag_bottom
    assert abs(drag_bottom["blankBelow"] - expected_blank) <= 6, (
        f"拖动到底后底部留白应稳定: {drag_bottom}"
    )

    final_layout = page.evaluate(LAYOUT_JS)
    assert abs(final_layout["scrollHeight"] - initial_scroll_height) <= 4, (
        f"拖动后 scrollHeight 漂移: {initial_scroll_height} -> {final_layout['scrollHeight']}"
    )
    assert not frontend_errors, f"前端出现错误: {frontend_errors}"

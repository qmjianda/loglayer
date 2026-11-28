import pytest
from playwright.sync_api import expect

from . import helpers

pytestmark = pytest.mark.e2e


def test_watch_keeps_position_and_allows_keyboard_follow(page, tmp_path):
    log = tmp_path / "follow.log"
    log.write_text("".join(f"historical line {i}\n" for i in range(300)), encoding="utf-8")
    helpers.open_file_via_picker(page, str(log))
    view = page.locator('[data-logviewer="true"]:visible')
    expect(view.locator(".log-row").first).to_be_visible()
    page.locator('button[title*="监视"]:visible').first.click()
    follow = page.get_by_role("button", name="自动跟随：关")
    expect(follow).to_be_visible()
    view.evaluate("(el) => { window.__watchView = el; }")
    with log.open("a", encoding="utf-8") as stream:
        stream.write("first append\n")
    expect(page.get_by_text("新增 1 行（原始日志）", exact=True)).to_be_visible(timeout=10_000)
    assert view.evaluate("(el) => el.scrollTop") == 0
    assert page.evaluate(
        "() => window.__watchView === document.querySelector('[data-logviewer=\"true\"]')"
    ), "刷新不得重挂载日志视图"
    page.get_by_role("button", name="回到末尾").press("Enter")
    expect(view.get_by_text("first append", exact=False)).to_be_visible()
    expect(follow).to_have_attribute("aria-pressed", "false")
    follow.press("Space")
    active = page.get_by_role("button", name="自动跟随：开")
    expect(active).to_be_focused()
    with log.open("a", encoding="utf-8") as stream:
        stream.write("second append\n")
    expect(view.get_by_text("second append", exact=False)).to_be_visible(timeout=10_000)
    expect(active).to_be_focused()
    assert view.evaluate("(el) => el.scrollHeight - el.clientHeight - el.scrollTop") <= 1

    # 跟随开启但用户离开底部：追加后保留阅读位置并提示
    view.evaluate("(el) => { el.scrollTop = 0; }")
    with log.open("a", encoding="utf-8") as stream:
        stream.write("third append\n")
    expect(page.get_by_text("新增 1 行（原始日志）", exact=True)).to_be_visible(timeout=10_000)
    assert view.evaluate("(el) => el.scrollTop") == 0
    assert page.evaluate(
        "() => window.__watchView === document.querySelector('[data-logviewer=\"true\"]')"
    ), "刷新不得重挂载日志视图"
    expect(active).to_be_focused()


def test_watch_displays_accumulated_lines_and_recovers_from_rotation(page, tmp_path):
    log = tmp_path / "rotate.log"
    log.write_text("historical entry\n", encoding="utf-8")
    helpers.open_file_via_picker(page, str(log))
    view = page.locator('[data-logviewer="true"]:visible')
    expect(view.get_by_text("historical entry")).to_be_visible()
    page.locator('button[title*="监视"]:visible').first.click()
    expect(page.get_by_text("监视中 · 已同步")).to_be_visible(timeout=10_000)
    with log.open("a", encoding="utf-8") as stream:
        stream.write("new 1\nnew 2\n")
    expect(page.get_by_text("新增 2 行（原始日志）")).to_be_visible(timeout=10_000)
    with log.open("a", encoding="utf-8") as stream:
        stream.write("new 3\nnew 4\nnew 5\n")
    expect(page.get_by_text("新增 5 行（原始日志）")).to_be_visible(timeout=10_000)
    log.rename(log.with_suffix(".old"))
    expect(page.get_by_text("暂无法更新 · 保留上次结果")).to_be_visible(timeout=10_000)
    expect(view.get_by_text("historical entry")).to_be_visible()
    log.write_text("replacement entry\n", encoding="utf-8")
    expect(page.get_by_text("文件已轮转", exact=True)).to_be_visible(timeout=10_000)
    expect(view.get_by_text("replacement entry")).to_be_visible()
    expect(view.get_by_text("historical entry")).to_have_count(0)
    expect(page.get_by_role("button", name="回到末尾")).to_have_count(0)


def test_watch_truncate_resets_content_and_labels_state(page, tmp_path):
    log = tmp_path / "truncate.log"
    log.write_text("one\ntwo\nthree\n", encoding="utf-8")
    helpers.open_file_via_picker(page, str(log))
    view = page.locator('[data-logviewer="true"]:visible')
    expect(view.get_by_text("three")).to_be_visible()
    page.locator('button[title*="监视"]:visible').first.click()
    expect(page.get_by_text("监视中 · 已同步")).to_be_visible(timeout=10_000)

    log.write_text("only\n", encoding="utf-8")
    expect(page.get_by_text("文件已截断", exact=True)).to_be_visible(timeout=10_000)
    expect(view.get_by_text("only")).to_be_visible()
    expect(view.get_by_text("three")).to_have_count(0)
    expect(page.get_by_role("button", name="回到末尾")).to_have_count(0)


def test_watch_zero_new_lines_updates_tail_text(page, tmp_path):
    log = tmp_path / "tail.log"
    log.write_text("tail without newline", encoding="utf-8")
    helpers.open_file_via_picker(page, str(log))
    view = page.locator('[data-logviewer="true"]:visible')
    expect(view.get_by_text("tail without newline")).to_be_visible()
    page.locator('button[title*="监视"]:visible').first.click()
    expect(page.get_by_text("监视中 · 已同步")).to_be_visible(timeout=10_000)

    with log.open("a", encoding="utf-8") as stream:
        stream.write(" extended")
    expect(page.get_by_text("末行已更新", exact=True)).to_be_visible(timeout=10_000)
    expect(view.get_by_text("tail without newline extended")).to_be_visible()
    expect(page.get_by_role("button", name="回到末尾")).to_have_count(0)


def test_filtered_append_never_offers_empty_tail_jump(page, tmp_path):
    log = tmp_path / "filtered.log"
    log.write_text("INFO keep\n", encoding="utf-8")
    helpers.open_file_via_picker(page, str(log))
    view = page.locator('[data-logviewer="true"]:visible')
    expect(view.get_by_text("INFO keep")).to_be_visible()
    page.locator('button[title*="监视"]:visible').first.click()
    expect(page.get_by_text("监视中 · 已同步")).to_be_visible(timeout=10_000)

    page.keyboard.press("Control+f")
    page.locator('input[placeholder="查找"]:visible').fill("ERROR")
    page.get_by_role("button", name="高亮").click()
    expect(page.get_by_role("button", name="过滤", exact=True)).to_be_visible()
    page.keyboard.press("Escape")

    with log.open("a", encoding="utf-8") as stream:
        stream.write("INFO appended but filtered\n")
    expect(page.get_by_text("新增 1 行（原始日志）", exact=True)).to_be_visible(timeout=10_000)
    expect(view.get_by_text("INFO appended but filtered")).to_have_count(0)
    expect(page.get_by_role("button", name="回到末尾")).to_have_count(0)


def _drag_tab_to_right(page, tab_name):
    tab = page.locator(f'.dv-tab:has-text("{tab_name}")').first
    tab.wait_for(state="visible", timeout=15000)
    tb = tab.bounding_box()
    assert tb
    content = page.locator(".dv-content-container").first.bounding_box()
    assert content
    page.mouse.move(tb["x"] + tb["width"] / 2, tb["y"] + tb["height"] / 2)
    page.mouse.down()
    page.wait_for_timeout(150)
    page.mouse.move(
        content["x"] + content["width"] * 0.9,
        content["y"] + content["height"] * 0.5,
        steps=25,
    )
    page.wait_for_timeout(250)
    page.mouse.up()
    page.wait_for_timeout(1000)
    assert page.locator('[data-logviewer="true"]:visible').count() >= 2


def test_split_panels_follow_independently(page, tmp_path):
    a = tmp_path / "split-a.log"
    b = tmp_path / "split-b.log"
    a.write_text("".join(f"a line {i}\n" for i in range(300)), encoding="utf-8")
    b.write_text("".join(f"b line {i}\n" for i in range(300)), encoding="utf-8")

    helpers.open_file_via_picker(page, str(a))
    helpers.open_file_via_picker(page, str(b))
    _drag_tab_to_right(page, "split-b.log")

    views = page.locator('[data-logviewer="true"]:visible')
    expect(views).to_have_count(2)
    left = views.nth(0)
    right = views.nth(1)

    # 右侧 B 处于激活状态：先启动 B 的监视
    page.locator('button[title*="监视"]:visible').first.click()
    expect(right.locator("xpath=..").get_by_text("监视中 · 已同步")).to_be_visible(timeout=10_000)

    # 激活左侧 A 并启动 A 的监视
    page.locator('.dv-tab:has-text("split-a.log")').first.click()
    page.locator('button[title*="监视"]:visible').first.click()
    left_root = left.locator("xpath=..")
    expect(left_root.get_by_text("监视中 · 已同步")).to_be_visible(timeout=10_000)

    left.evaluate("(el) => { el.scrollTop = el.scrollHeight; }")
    right.evaluate("(el) => { el.scrollTop = 500; }")
    left_root.get_by_role("button", name="自动跟随：关").press("Space")
    active = left_root.get_by_role("button", name="自动跟随：开")
    expect(active).to_be_focused()

    with a.open("a", encoding="utf-8") as stream:
        stream.write("a appended follow line\n")
    expect(left.get_by_text("a appended follow line", exact=False)).to_be_visible(timeout=10_000)
    assert left.evaluate("(el) => el.scrollHeight - el.clientHeight - el.scrollTop") <= 1
    assert right.evaluate("(el) => el.scrollTop") == 500
    expect(active).to_be_focused()


def test_watch_hint_is_readable_in_light_theme(page, tmp_path):
    log = tmp_path / "light-watch.log"
    log.write_text("one line\n", encoding="utf-8")
    helpers.open_file_via_picker(page, str(log))
    page.locator('button[title*="监视"]:visible').first.click()
    expect(page.get_by_text("监视中 · 已同步")).to_be_visible(timeout=10_000)

    page.keyboard.press("Control+,")
    page.get_by_test_id("settings-panel").get_by_role("button", name="外观").click()
    page.get_by_role("button", name="浅色").click()
    page.get_by_test_id("settings-panel").get_by_role("button", name="保存").click()
    page.wait_for_function(
        "() => document.documentElement.getAttribute('data-theme') === 'light'"
    )

    with log.open("a", encoding="utf-8") as stream:
        stream.write("appended\n")
    hint = page.get_by_text("新增 1 行（原始日志）", exact=True)
    expect(hint).to_be_visible(timeout=10_000)
    color = hint.evaluate("(el) => getComputedStyle(el).color")
    nums = [int(n) for n in color.replace("rgb(", "").replace(")", "").split(",")[:3]]
    assert all(n < 160 for n in nums), f"浅色主题监视提示应使用深色文字，实际 {color}"


def test_closed_panel_is_not_reopened_by_late_watch(page, tmp_path):
    a = tmp_path / "close-a.log"
    b = tmp_path / "close-b.log"
    a.write_text("".join(f"a line {i}\n" for i in range(100)), encoding="utf-8")
    b.write_text("".join(f"b line {i}\n" for i in range(100)), encoding="utf-8")

    helpers.open_file_via_picker(page, str(a))
    helpers.open_file_via_picker(page, str(b))
    _drag_tab_to_right(page, "close-b.log")

    page.locator('.dv-tab:has-text("close-a.log")').first.click()
    page.locator('button[title*="监视"]:visible').first.click()
    expect(page.get_by_text("监视中 · 已同步")).to_be_visible(timeout=10_000)

    right = page.locator('[data-logviewer="true"]:visible').nth(1)
    right.evaluate("(el) => { el.scrollTop = 300; }")
    with a.open("a", encoding="utf-8") as stream:
        stream.write("late append\n")

    tab = page.locator('.dv-tab:has-text("close-a.log")').first
    tab.hover()
    tab.locator(".dv-default-tab-action .dv-svg").first.click()
    expect(page.locator('.dv-tab:has-text("close-a.log")')).to_have_count(0)

    page.wait_for_timeout(2500)
    expect(page.locator('.dv-tab:has-text("close-a.log")')).to_have_count(0)
    remaining = page.locator('[data-logviewer="true"]:visible').first
    expect(remaining.get_by_text("b line 0")).to_be_visible()
    assert remaining.evaluate("(el) => el.scrollTop") == 300

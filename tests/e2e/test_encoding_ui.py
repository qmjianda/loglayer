"""编码 UI e2e：GBK 打开、状态栏切换与监视追加。

追溯 spec: file-encoding-support → 自动检测常见日志编码 / 手动切换编码 /
文件监视按会话编码追加。前置：backend(12345) + vite(3000)，由 conftest 启动。
"""

import pytest
from playwright.sync_api import expect

from . import helpers

pytestmark = pytest.mark.e2e

LINES = [
    "2026-12-15 10:00:00 INFO 启动成功",
    "2026-12-15 10:00:01 ERROR 数据库连接失败",
    "2026-12-15 10:00:02 INFO 重试完成",
]
APPENDED = "2026-12-15 10:05:00 ERROR 追加 中文"


@pytest.fixture()
def gbk_log(tmp_path):
    path = tmp_path / "gbk-encoding.log"
    path.write_bytes(("\n".join(LINES) + "\n").encode("gbk"))
    return path


@pytest.mark.usefixtures("frontend_errors")
def test_gbk_file_switches_encoding_and_appends(page, gbk_log, frontend_errors):
    helpers.open_file_via_picker(page, str(gbk_log))
    view = page.locator('[data-logviewer="true"]:visible')
    expect(view.get_by_text("数据库连接失败")).to_be_visible()

    select = page.get_by_label("文件编码")
    expect(select).to_have_value("auto")
    expect(select.locator('option[value="auto"]')).to_contain_text("GBK", timeout=15000)

    # 手动切到 UTF-8：GBK 字节无法严格按 UTF-8 解码，后端拒绝切换并给出候选编码
    select.select_option("utf-8")
    expect(page.get_by_text("编码不匹配")).to_be_visible(timeout=10000)
    expect(select).to_have_value("auto", timeout=10000)
    expect(view.get_by_text("数据库连接失败")).to_be_visible(timeout=10000)

    # 显式选择 GBK 可以切换成功并保持内容
    select.select_option("gbk")
    expect(select).to_have_value("gbk", timeout=15000)
    expect(view.get_by_text("数据库连接失败")).to_be_visible(timeout=10000)

    # 切回自动检测：重新识别 GBK
    select.select_option("auto")
    expect(select).to_have_value("auto", timeout=15000)
    expect(view.get_by_text("数据库连接失败")).to_be_visible(timeout=15000)

    # 监视追加 GBK 行：按会话编码切分与解码
    page.locator('button[title*="监视"]:visible').first.click()
    expect(page.get_by_text("监视中 · 已同步")).to_be_visible(timeout=10000)
    with gbk_log.open("ab") as stream:
        stream.write((APPENDED + "\n").encode("gbk"))
    expect(page.get_by_text("新增 1 行（原始日志）", exact=True)).to_be_visible(timeout=10000)
    expect(view.get_by_text("追加 中文")).to_be_visible(timeout=10000)

    unexpected = [e for e in frontend_errors if "status of 422" not in e]
    assert not unexpected, f"前端出现错误: {unexpected}"

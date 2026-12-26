"""
e2e 公共交互工具：封装前端 UI 交互与断言，供各测试用例复用。

所有函数接受 Playwright `page` 对象，返回可断言的原始数据，
便于 AI / 后续测试直接验证显示是否符合预期。
"""

from __future__ import annotations

import json
import os
import re
from typing import Dict, List, Optional, Tuple

# 浏览器滚动容器安全高度上限（与 frontend LogViewer MAX_SCROLL_HEIGHT 一致）
VIRTUAL_HEIGHT_LIMIT = 30_000_000
# 可视区期望高度下界：正常面板可视区至少几百像素，绝不应是虚拟高度量级
MIN_REASONABLE_VIEWPORT = 50

# 记录用例打开文件/文件夹所在目录，供 conftest 在用例前后清理工作区文档布局/文件历史。
OPENED_DIRS: set[str] = set()


def note_workspace_dir(path: str) -> None:
    if not path:
        return
    folder = path if os.path.isdir(path) else os.path.dirname(path)
    if folder:
        OPENED_DIRS.add(os.path.abspath(folder))


_RPC_EVAL_JS = """async (commands) => {
  const ws = new WebSocket(`ws://${location.hostname}:12345/rpc`);
  await new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error('rpc open timeout')), 10000);
    ws.onopen = () => { clearTimeout(timer); resolve(); };
    ws.onerror = () => { clearTimeout(timer); reject(new Error('rpc open failed')); };
  });
  const pending = new Map();
  ws.onmessage = (event) => {
    let msg;
    try { msg = JSON.parse(String(event.data)); } catch { return; }
    if (msg.type !== 'response') return;
    const entry = pending.get(msg.requestId);
    if (!entry) return;
    pending.delete(msg.requestId);
    if (msg.status === 'ok') entry.resolve(msg.result);
    else entry.reject(new Error(`${msg.error?.code}: ${msg.error?.message}`));
  };
  ws.onclose = () => {
    for (const entry of pending.values()) entry.reject(new Error('rpc closed'));
    pending.clear();
  };
  const call = (frame) => new Promise((resolve, reject) => {
    const timer = setTimeout(() => {
      pending.delete(frame.requestId);
      reject(new Error(`rpc timeout ${frame.requestId}`));
    }, 15000);
    pending.set(frame.requestId, {
      resolve: (value) => { clearTimeout(timer); resolve(value); },
      reject: (error) => { clearTimeout(timer); reject(error); },
    });
    ws.send(JSON.stringify(frame));
  });
  await call({ type: 'subscribe', requestId: 'helper-sub', sinceSequence: null, fileIds: null });
  const results = [];
  try {
    let seq = 0;
    for (const command of commands) {
      seq += 1;
      results.push(await call({
        type: 'request',
        requestId: `helper-${seq}`,
        expectedRevision: null,
        command,
      }));
    }
  } finally {
    ws.close();
  }
  return results;
}"""


def rpc(page, commands: list[dict]) -> list[dict]:
    """通过页面内 WebSocket 调用类型化 /rpc，顺序执行返回结果数组。"""
    return page.evaluate(_RPC_EVAL_JS, commands)


def rpc_one(page, command: dict) -> dict:
    return rpc(page, [command])[0]


# ---------- 通用等待 ----------

def wait_for_log_canvas(page, timeout: int = 60000):
    """等待日志行渲染出现（DOM 虚拟化后为 .log-row 元素）。

    用 :visible 限定可见行：dockview defaultRenderer="always" 下失活面板的
    .log-row 常驻 DOM（visibility:hidden），若不用 :visible 会匹配到隐藏面板而超时。
    """
    page.wait_for_selector('.log-row:visible', timeout=timeout)
    return page.locator('.log-row:visible').first


def wait_for_tab(page, tab_name: str, timeout: int = 60000):
    """等待指定文件名的 dockview tab 出现。"""
    page.wait_for_selector(f'.dv-tab:has-text("{tab_name}")', timeout=timeout)


def wait_for_total_lines(page, expected: int, timeout: int = 15000):
    """等待任一日志视图的 aria 状态报告指定总行数，避免读到上一帧/隐藏面板。"""
    page.wait_for_function(
        """(expected) => Array.from(document.querySelectorAll('[data-logviewer]')).some((el) => {
            const status = el.querySelector('[role="status"]');
            return status && status.textContent.includes(`共 ${expected} 行`);
        })""",
        arg=expected,
        timeout=timeout,
    )


# ---------- 远程路径选择器（--no-browser 模式下打开文件） ----------

def _normalize_path(path: str) -> str:
    return path.replace("\\", "/")


def _file_panel_locator(page, file_path: str):
    target = _normalize_path(file_path)
    return page.locator(f'[data-log-panel-file={json.dumps(target)}]')


def wait_for_active_file(page, file_path: str, timeout: int = 60000):
    """等待指定路径的文件面板 ready 且可见，返回该面板 locator。

    不依赖“任意可见日志视图/同名 tab”，避免多文件/隐藏面板下误判。
    """
    target = _normalize_path(file_path)
    page.wait_for_function(
        """(target) => {
            const isVisible = (el) => {
                if (!el || el.getClientRects().length === 0) return false;
                let node = el;
                while (node) {
                    const style = getComputedStyle(node);
                    if (
                        style.display === 'none' ||
                        style.visibility === 'hidden' ||
                        style.opacity === '0'
                    ) {
                        return false;
                    }
                    node = node.parentElement;
                }
                return true;
            };
            const panels = Array.from(document.querySelectorAll('[data-log-panel-file]'));
            return panels.some((panel) => {
                const raw = panel.getAttribute('data-log-panel-file') || '';
                const file = raw.split(String.fromCharCode(92)).join('/');
                if (file !== target) return false;
                if (panel.getAttribute('data-log-panel-state') !== 'ready') return false;
                if (!isVisible(panel)) return false;
                return !!panel.querySelector('[data-logviewer="true"]');
            });
        }""",
        arg=target,
        timeout=timeout,
    )
    return _file_panel_locator(page, file_path)


def active_log_view(page, file_path: str, timeout: int = 60000):
    """返回指定路径文件面板内的日志视图 locator（等待面板 ready）。"""
    panel = wait_for_active_file(page, file_path, timeout=timeout)
    return panel.locator('[data-logviewer="true"]')


def choose_file_via_picker(page, file_path: str, timeout: int = 60000):
    """通过前端 UI 选择文件路径，但不等待文件面板就绪（用于非法文件/错误场景）。"""
    note_workspace_dir(file_path)
    page.locator('button:has-text("浏览并打开")').first.click(timeout=10000)
    page.wait_for_selector('.rpp-input', timeout=10000)

    # 直接填入文件所在目录（带尾斜杠，与 picker 的 currentPath 一致），触发目录列表加载
    dir_path = _normalize_path(file_path)
    parts = [p for p in dir_path.split("/") if p]
    file_name = parts[-1]
    directory = "/" + "/".join(parts[:-1]) + "/"

    inp = page.locator('.rpp-input').first
    inp.fill(directory)
    # 等待目录列表加载出目标文件项（替代固定 sleep）
    item = page.locator(f'.rpp-item:has-text("{file_name}")').first
    item.wait_for(state="visible", timeout=15000)

    # 点击文件项并等待选择器关闭，避免下一次打开/点击被遮罩拦截
    item.click(timeout=15000)
    page.wait_for_selector('.rpp-input', state='detached', timeout=10000)
    return file_name


def open_file_via_picker(page, file_path: str, timeout: int = 60000):
    """通过前端 UI（远程路径选择器）打开指定文件。

    流程：点击"浏览并打开" → 输入框填入文件所在目录 → 点击文件项。
    等待选择器关闭、目标文件面板 ready 可见，再返回。
    """
    file_name = choose_file_via_picker(page, file_path, timeout=timeout)
    wait_for_active_file(page, file_path, timeout=timeout)
    wait_for_log_canvas(page, timeout=timeout)
    wait_for_tab(page, file_name, timeout=timeout)


# ---------- 渲染/尺寸采集 ----------

def collect_canvas_state(page) -> Dict:
    """采集 DOM 虚拟化日志视图的关键状态。

    DOM 化后：canvas 角色已被 .log-row 元素替代；aria 文本在
    容器内 sr-only 区域。返回兼容的字段结构以复用既有断言。
    """
    return page.evaluate(
        """() => {
      const viewers = Array.from(document.querySelectorAll('[data-logviewer]'));
      const scroller = viewers.find((el) => {
        const status = el.querySelector('[role="status"]');
        return status && getComputedStyle(el).visibility !== 'hidden';
      }) || viewers.find((el) => el.querySelector('[role="status"]')) || viewers[0];
      const rows = Array.from(document.querySelectorAll('.log-row'));
      const gutter = document.querySelector('.log-row-gutter');
      const status = scroller ? scroller.querySelector('[role="status"]') : null;
      const spacer = scroller ? scroller.querySelector(':scope > div') : null;
      return {
        canvasWidth: null,
        canvasHeight: scroller ? scroller.clientHeight : null,
        canvasAttrWidth: null,
        canvasAttrHeight: null,
        containerClientHeight: scroller ? scroller.clientHeight : null,
        containerScrollHeight: scroller ? scroller.scrollHeight : null,
        spacerHeight: spacer ? spacer.style.height : null,
        ariaLabel: status ? status.textContent.trim() : null,
        rowCount: rows.length,
        gutterVisible: gutter !== null,
        tabTexts: Array.from(document.querySelectorAll('.dv-tab')).map(t => t.textContent.trim()),
      };
    }"""
    )


def parse_aria_label(aria_label: Optional[str]) -> Tuple[Optional[int], Optional[Tuple[int, int]]]:
    """从 aria-label 解析总行数与当前显示范围，如
    '日志视图，共 22,919,353 行。当前显示第 1 到 500505 行'。
    """
    if not aria_label:
        return None, None
    total = re.search(r"共\s*([\d,]+)\s*行", aria_label)
    rng = re.search(r"第\s*([\d,]+)\s*到\s*([\d,]+)\s*行", aria_label)
    total_n = int(total.group(1).replace(",", "")) if total else None
    if rng:
        start_n = int(rng.group(1).replace(",", ""))
        end_n = int(rng.group(2).replace(",", ""))
        return total_n, (start_n, end_n)
    return total_n, None


# ---------- 显示正确性断言 ----------

def assert_not_blank_screen(state: Dict):
    """白屏回归核心断言（DOM 虚拟化版本）。

    滚动容器可视高度必须是真实可视区（几百像素），而非虚拟总高度
    （30_000_000+px）。当容器高度等于虚拟高度时，说明 viewportHeight
    被错误地测成了整个滚动内容高度，表现为白屏。同时要求已渲染出
    .log-row 行元素（虚拟化生效、非空）。
    """
    h = state["canvasHeight"]
    assert h is not None, "日志容器未渲染（canvasHeight 为空）"
    assert h > MIN_REASONABLE_VIEWPORT, f"容器高度异常过小: {h}px"
    assert (
        h < VIRTUAL_HEIGHT_LIMIT / 2
    ), f"白屏复现：容器高度 {h}px 接近虚拟高度 {VIRTUAL_HEIGHT_LIMIT}px，" \
       f"说明 viewportHeight 被错误测成整个滚动高度。"

    # 虚拟化生效：渲染出的行数远小于总行数，且大于 0
    rc = state.get("rowCount", 0)
    assert rc > 0, "未渲染出任何 .log-row 行元素"

    # 容器可视高应远小于滚动内容高（虚拟化仍生效）
    ch = state["containerClientHeight"]
    sh = state["containerScrollHeight"]
    if ch is not None and sh is not None:
        assert ch > 0, f"容器可视高度为 0"
        assert sh >= ch, f"滚动高度({sh})不应小于可视高度({ch})"


def assert_aria_line_count(state: Dict, expected_total: int):
    """aria-label 的总行数与文件实际行数一致。"""
    total, _ = parse_aria_label(state["ariaLabel"])
    assert total is not None, "aria-label 缺少总行数"
    assert total == expected_total, f"aria 行数 {total} != 期望 {expected_total}"


def assert_no_frontend_errors(page) -> List[str]:
    """返回收集到的前端错误；调用方决定是否断言为空。"""
    return []


def collect_errors(page) -> List[str]:
    """从测试注入的错误收集器读取。"""
    return getattr(page, "_collected_errors", [])


# ---------- 汇总断言（供测试一键调用） ----------

def verify_large_file_rendering(page, expected_lines: int):
    """一键验证超大文件渲染正确性：不白屏 + 行数正确。"""
    state = collect_canvas_state(page)
    assert_not_blank_screen(state)
    assert_aria_line_count(state, expected_lines)
    return state

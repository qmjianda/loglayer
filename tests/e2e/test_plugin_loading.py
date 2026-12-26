"""
外部标准插件加载 e2e 测试（standardize-plugin-system）。

覆盖验收场景：
1. 应用启动后从内置 demo 插件注册表提供 demo-plugin：
   RPC get_layer_registry 含 demo.basics:anonymize（TRANSFORM，后端 logic 引擎）
   RPC get_ui_widgets 含 demo.basics:system-stats（statusbar 槽位）
2. 状态栏渲染出 System Stats widget（声明式元数据 → 静态 renderer）
3. 对已打开文件应用 anonymize 转换层后，处理输出中 IPv4 被 [MASKED] 替换

前置：backend(12345) + vite(3000)，conftest 自动启动。
"""

import json
import os
import tempfile

import pytest

from . import helpers

pytestmark = pytest.mark.e2e


@pytest.mark.usefixtures("frontend_errors")
def test_external_demo_plugin_discovered_and_widget_rendered(page, frontend_errors):
    """demo 插件被发现：注册表与状态栏 widget 均可见。"""
    registry = helpers.rpc_one(page, {"kind": "get_layer_registry"})
    types = [item["type"] for item in registry["entries"]]
    assert "demo.basics:anonymize" in types

    widgets = helpers.rpc_one(page, {"kind": "get_ui_widgets"})
    widget_types = [w["type"] for w in widgets["widgets"]]
    assert "demo.basics:system-stats" in widget_types

    # widget 数据按 refresh_interval 轮询，等待状态栏出现数据文本
    has_widget_text = page.wait_for_function(
        """() => {
          const bars = document.querySelectorAll('div.h-6');
          for (const bar of bars) {
            const t = bar.innerText || '';
            if (t.includes('System Stats') || t.includes('CPU')) return true;
          }
          return false;
        }""",
        timeout=15_000,
    )
    assert has_widget_text


@pytest.fixture(scope="module")
def masked_log():
    with tempfile.TemporaryDirectory() as d:
        path = os.path.join(d, "ips.log")
        with open(path, "w", encoding="utf-8") as f:
            for i in range(20):
                f.write(f"line {i} from 192.168.1.42 action=login\n")
        yield path


@pytest.mark.usefixtures("frontend_errors")
def test_external_transform_masks_processed_output(page, masked_log, frontend_errors):
    """应用 anonymize 转换层后，处理输出中 IP 被 [MASKED]。"""
    helpers.open_file_via_picker(page, masked_log)

    file_id = "e2e-demo-plugin"
    try:
        helpers.rpc(
            page,
            [
                {
                    "kind": "open_file",
                    "fileId": file_id,
                    "path": masked_log,
                    "encoding": None,
                },
                {
                    "kind": "apply_view",
                    "fileId": file_id,
                    "layers": [
                        {
                            "id": "l1",
                            "type": "demo.basics:anonymize",
                            "name": "anonymize",
                            "enabled": True,
                            "isLocked": None,
                            "isCollapsed": None,
                            "isSystemManaged": None,
                            "groupId": None,
                            "config": {},
                        }
                    ],
                    "search": None,
                },
            ],
        )
        masked = False
        for _ in range(20):
            result = helpers.rpc_one(
                page,
                {
                    "kind": "read_visible_lines",
                    "fileId": file_id,
                    "startLine": 0,
                    "count": 5,
                    "sessionId": None,
                    "revision": None,
                },
            )
            if "[MASKED]" in json.dumps(result, ensure_ascii=False):
                masked = True
                break
            page.wait_for_timeout(500)
    finally:
        try:
            helpers.rpc_one(page, {"kind": "close_file", "fileId": file_id})
        except Exception:
            pass

    assert masked is True, f"processed output never contained [MASKED]: {masked}"

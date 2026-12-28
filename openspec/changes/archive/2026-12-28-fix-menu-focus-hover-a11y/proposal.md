# Proposal

## Why

- 日志右键菜单打开时聚焦首项，但按 Escape、选择菜单项或点击外部关闭后不归还焦点：焦点随 portal 卸载落回 `body`；菜单打开时 Tab 会离开菜单容器，菜单仍显示但方向键/Escape 不再响应（可访问性阻断）。同类自研菜单 `AddLayerMenu` 也存在关闭后焦点丢失、Tab 逃逸问题。
- 列表中仅通过悬停显示的危险/辅助操作按钮（删除书签、移除最近文件、从历史删除、删除搜索历史、删除预设）使用 `opacity-0 group-hover:opacity-100`，键盘 Tab 聚焦时仍为透明（可聚焦但不可见）；删除预设按钮仅依赖 `title` 作为名称。

## What Changes

- 新增共享 `useFocusReturn` Hook：菜单挂载时记录打开前焦点（无有效焦点时退回指定 fallback），卸载时若焦点未被移到容器外其他可交互元素则归还；外部点击新控件不抢回焦点。
- `utils/keyboard.ts` 新增 `getFocusableElements`/`trapTabFocus`：在容器内全部可聚焦控件（含嵌套色板子项）间循环 Tab/Shift+Tab。
- `LogViewer` 右键菜单拆为仅打开时挂载的 `ContextMenuPopup` 并接入焦点归还；`[data-logviewer]` 作为 fallback 可聚焦容器（`tabIndex={-1}`）；菜单 keyboard 处理器接入 Tab 陷阱。
- `AddLayerMenu` 接入共享焦点归还与 Tab 陷阱；删除预设按钮补 `aria-label="删除预设"`。
- 5 处悬停显隐操作按钮统一补 `focus-visible:opacity-100`；新增源码静态契约测试 `hoverActionGuard.test.ts` 防止新增遗漏。
- 组件测试 + light E2E（焦点归还/Tab 循环）先红后绿看护。

## Capabilities

### Modified Capabilities

- `log-overlays`：新增弹出菜单（日志右键菜单/添加图层菜单）焦点归还与键盘焦点循环要求。
- `accessible-modal-dialogs`：新增悬停显隐操作控件键盘聚焦可见与可访问名称要求。

## Impact

- 仅前端 `LogViewer.tsx`、`LogViewerOverlays.tsx`、`AddLayerMenu.tsx`、`InspectorBookmarks.tsx`、`UnifiedPanel.tsx`、`SearchPanel.tsx`、`useFocusReturn.ts`、`utils/keyboard.ts`、对应测试与 `tests/e2e/test_analysis_workflow.py`；后端协议/RPC/README/HelpPanel/版本号/依赖无变化。

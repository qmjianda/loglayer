# Design

- **根因**：
  1. 日志右键菜单（`LogViewer`/`LogViewerOverlays`）已实现 `role="menu"`/`role="menuitem"`、首项聚焦、Tab 循环与 `↑/↓/Home/End` 方向键，但逻辑是内联的；`AddLayerMenu` 在后续补齐焦点归还/Tab 循环时未接入菜单 ARIA 与方向键导航，形成同类自研菜单行为漂移。
  2. `HighlightColorMenu` 的色板子菜单没有 `role="menu"`，色块按钮没有 `role="menuitem"`，方向键导航无法进入子菜单项。
  3. `InspectorPanel` 触发按钮只有 `title`，未声明菜单弹出与展开状态。
- **共享防线**：
  - `utils/keyboard.ts` 新增 `getMenuItems` / `handleMenuKeyDown` / `syncRovingTabIndex`，沿用既有 `trapTabFocus`：菜单项限定 `[role="menuitem"]:not([disabled]):not([aria-disabled="true"])` 且排除 `hidden`/`aria-hidden`。
  - `handleMenuKeyDown`：Tab/Shift+Tab 继续在容器全部可聚焦控件间循环（兼容高亮色板子项）；`ArrowDown`/`ArrowUp` 在菜单项间循环，`Home`/`End` 到首/末项。
  - `syncRovingTabIndex`：仅当前聚焦菜单项 `tabIndex=0`，其余 `-1`，当前项不在容器时回退首项；菜单打开聚焦首项与容器 `onFocus` 时同步。
- **全仓扫描结论**：
  - 自研 portal 菜单：`LogViewerOverlays` 右键菜单（已有 ARIA/方向键 → 改用共享 helper 并接入 roving）、`AddLayerMenu`（缺 ARIA/方向键 → 本轮修复）、`HighlightColorMenu` 子菜单（补 ARIA）、`InspectorPanel` 触发按钮（补 ARIA）。
  - Radix `ContextMenu`/对话框、`BookmarkPopover`/`SavePresetPopover` 已有独立焦点/弹层防线；`CommandPalette`/`WorkspaceSearchPanel` 为 combobox/listbox 语义（方向键已有）。
  - 未纳入：色板子菜单 `ArrowRight` 进入/`ArrowLeft` 返回的层次化子菜单键盘开合（P2 候选，当前可用 Tab/方向键进入色块）。
- **不改变**：关闭行为、焦点归还、点击外部关闭、Tab 循环范围与既有菜单回调语义；仅新增 ARIA、方向键 roving 与焦点可见样式。

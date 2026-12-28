# Design

- **根因归类**：
  1. 自研弹出菜单只处理打开时聚焦与 Escape 拦截，缺少统一的「打开前焦点捕获 → 关闭卸载归还」与「Tab 焦点循环」防线；portal 卸载后焦点落回 `body`，Tab 可把焦点移出菜单使菜单失去键盘控制。
  2. 操作按钮仅用 `group-hover:opacity-100` 显隐，未覆盖 `:focus-visible` 键盘焦点路径；仅图标按钮缺显式可访问名称。
- **共享防线**：
  - `hooks/useFocusReturn.ts` 统一焦点归还：捕获 `document.activeElement`（排除 body/html），无有效焦点时用 fallback；卸载清理时若当前焦点已在容器外可交互元素上则不抢回，避免外部点击被拉回。
  - `utils/keyboard.ts` 新增 `getFocusableElements`/`trapTabFocus`，按文档序覆盖嵌套子菜单按钮（高亮色板）并跳过禁用/hidden/aria-hidden 控件。
  - `LogViewerOverlays` 将右键菜单拆为条件挂载的 `ContextMenuPopup`，由 `useFocusReturn` 在挂载时捕获焦点并在关闭卸载时归还；`LogViewer` 的 `[data-logviewer]` 增加 `tabIndex={-1}` 作为无预置焦点时的归属容器；`AddLayerMenu` 复用同一 Hook 与 `trapTabFocus`。
  - `components/hoverActionGuard.test.ts` 静态扫描生产源码：任何同时含 `opacity-0` 与 `group-hover...:opacity-100` 的 `className` 必须含 `focus-visible:opacity-100`。
- **全仓扫描结论**：
  - 菜单/浮层：`rg "role=\"menu\"|role=\"menuitem\"|createPortal|AddLayerMenu|usePopoverDismiss"`。Radix `ContextMenuPrimitive`（FileTree）自带焦点管理；`BookmarkPopover`/`SavePresetPopover` 已接入轮 5 `usePopoverDismiss`；`HighlightColorMenu` 是右键菜单子项，不独立管理焦点；自研 portal 菜单仅 `LogViewer` 右键菜单与 `AddLayerMenu`，均已修复。
  - 悬停显隐控件：`rg "opacity-0" frontend/src --glob '*.tsx'` 命中 5 处仅 hover 显隐操作按钮（InspectorBookmarks / UnifiedPanel ×2 / SearchPanel / AddLayerMenu），全部补 `focus-visible:opacity-100`；`JsonTreeView` 复制按钮与侧栏/检视台拖拽手柄已有 `focus-visible:opacity-100` 不受影响；`Sidebar` 图标 tooltip 为补充信息（按钮已有 `aria-label`/`title`），非交互阻断不纳入本轮。
- **不改变**：菜单定位/视口避让、Escape 捕获与阻止冒泡、Arrow/Home/End 行为、主题 token、后端接口。

# Proposal

## Why

- “添加图层”下拉菜单由自研 portal 渲染，只实现了焦点归还、Escape 关闭与 Tab 循环，缺少 `role="menu"`/`role="menuitem"` 语义与 `↑/↓/Home/End` 方向键导航（同仓日志右键菜单已具备），键盘/读屏用户无法按菜单模式操作。
- 同族自研菜单项缺少统一键盘防线：日志右键菜单内联实现方向键逻辑，添加图层菜单未复用；高亮色板子菜单容器与色块按钮未声明 `menu`/`menuitem` 语义，方向键导航会跳过色板子项。
- 触发按钮缺少 `aria-haspopup="menu"`/`aria-expanded` 状态同步，菜单展开状态对辅助技术不可见。

## What Changes

- `frontend/src/utils/keyboard.ts` 新增共享菜单防线：`getMenuItems`、`handleMenuKeyDown`（Tab 循环 + `↑/↓/Home/End` 循环聚焦）、`syncRovingTabIndex`（仅当前激活项 `tabIndex=0`，其余 `-1`）。
- `AddLayerMenu` 声明 `role="menu"`/可访问名称与全部菜单项 `role="menuitem"`，接入共享键盘/roving 防线，焦点可见态使用主题色 token。
- `LogViewer` 右键菜单与 `HighlightColorMenu` 子菜单复用同一共享防线并补全子菜单 ARIA 语义；`InspectorPanel` 添加图层触发按钮同步 `aria-haspopup`/`aria-expanded`。
- 先红后绿：共享键盘契约单测、组件测试与真实浏览器 E2E 断言（含浅色主题 token）。

## Capabilities

### Modified Capabilities

- `log-overlays`：新增「自研弹出菜单声明 ARIA 菜单语义并支持方向键 roving 聚焦」Requirement。

## Impact

- 仅 `frontend/src`（`utils/keyboard.ts`、`AddLayerMenu`、`LogViewer`/`LogViewerOverlays`、`HighlightColorMenu`、`InspectorPanel`）及测试、E2E；协议/后端/README/HelpPanel/版本号/依赖无变化。

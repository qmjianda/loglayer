# Proposal

## Why

`InspectorPanel.tsx` 693 行，`renderAddMenu` 约 220 行并在每个条目内重建 `ICON_LIBRARY`；保存预设浮层与工具栏 JSX 也内联在主组件。折叠状态用反向布尔（`sections.layers: false` 表示展开）表达，新增区域时容易写反。现有 9 个用例未覆盖菜单开合/外部关闭/预设命名浮层。

## What Changes

- 新增 `components/inspector/AddLayerMenu.tsx`：内置/插件/预设分组菜单，`ICON_LIBRARY` 提到模块级；点击外部关闭。
- 新增 `components/inspector/SavePresetPopover.tsx`：命名输入、确认/取消、Enter/Escape。
- `InspectorPanel` 折叠状态改为显式 `expandedSections`（layers=true, bookmarks=false）。
- 主组件只保留布局与回调编排；现有 9 个用例保持通过。
- 新增测试：菜单打开/外部关闭、预设保存/取消、默认展开与折叠切换。

## Capabilities

### New Capabilities

- `inspector-panel-menu`: 添加图层菜单、预设命名浮层与折叠区状态契约。

### Modified Capabilities

（无）

## Impact

- `frontend/src/components/InspectorPanel.tsx`
- `frontend/src/components/inspector/AddLayerMenu.tsx`（新增）
- `frontend/src/components/inspector/SavePresetPopover.tsx`（新增）
- `frontend/src/components/InspectorPanel.test.tsx`

# Design

## Decisions

1. **AddLayerMenu**
   - Props：`anchorRect`、`registry`、`presets`、`onAddLayer`、`onApplyPreset`、`onDeletePreset`、`onClose`。
   - 主组件在打开时读取按钮 rect 并传入；菜单仍 `createPortal(..., document.body)`。
   - 点击外部（mousedown）关闭；菜单内 mousedown 不冒泡。
   - `ICON_LIBRARY` 为模块级常量，按 `entry.icon` 取；未知 icon 回退 default。

2. **SavePresetPopover**
   - Props：`onConfirm(name)`、`onClose`。
   - 内部管理 `name` 与输入聚焦；Enter 确认，Escape 取消；空名称禁用确认。
   - 主组件仅在 `isSaveOpen` 时渲染。

3. **折叠状态**
   - `expandedSections: Record<'layers' | 'bookmarks', boolean>`，默认 `{ layers: true, bookmarks: false }`。
   - 渲染条件与箭头旋转都直接读 `expandedSections`，消除反向语义。

4. **行为保持**
   - 工具栏按钮标题、菜单位置、分组文案、预设合并语义、9 个现有用例不变。

## Test Strategy

- 现有 `InspectorPanel.test.tsx` 9 例不改。
- 新增：
  - 默认图层区展开（添加图层按钮可见）、点击“图层”折叠后隐藏；
  - 打开菜单显示“核心图层”，点击外部关闭；
  - 保存预设：输入名称确认回调、取消关闭、空名称禁用确认。
- `npm test` / `tsc` / `lint` / `format` / e2e 回归。

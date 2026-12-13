# Tasks

## 1. 验收测试（先红）

- [x] 1.1 现有 9 例保持；新增默认图层展开/点击折叠。
- [x] 1.2 新增添加菜单打开、点击外部关闭。
- [x] 1.3 新增预设命名浮层确认/取消/空名称禁用。
- [x] 1.4 运行测试确认失败（红，组件/语义不存在）。

## 2. 实现

- [x] 2.1 新增 `inspector/AddLayerMenu.tsx`，ICON_LIBRARY 模块级。
- [x] 2.2 新增 `inspector/SavePresetPopover.tsx`。
- [x] 2.3 `InspectorPanel` 改用 `expandedSections` 与两个子组件。
- [x] 2.4 新增测试转绿（19 passed），现有 9 例不改。

## 3. 验证

- [x] 3.1 `npx vitest run` 相关 19 passed
- [x] 3.2 `npx tsc --noEmit`
- [x] 3.3 `npm run lint` / `npm run format:check`
- [x] 3.4 `npm test` 全绿（78 files / 406 tests，147.02s）
- [x] 3.5 `npm run e2e` 58 passed（224.74s）

## 4. 收尾

- [x] 4.1 `openspec-cn validate inspector-panel-menu --strict`
- [x] 4.2 归档变更

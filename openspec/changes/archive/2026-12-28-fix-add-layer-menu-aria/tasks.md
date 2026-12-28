# Tasks

## 1. 复现（红）

- [x] 1.1 `keyboard.test.ts` 共享菜单项收集/方向键/roving 契约用例（旧实现导出缺失先红）。
- [x] 1.2 `AddLayerMenu.test.tsx` 菜单 ARIA 语义、方向键/Home/End 与 roving tabIndex 用例（旧实现无角色/不移动焦点先红）。
- [x] 1.3 `InspectorPanel.test.tsx` 触发按钮 `aria-haspopup`/`aria-expanded` 同步用例（旧实现缺失先红）。

## 2. 实现

- [x] 2.1 `utils/keyboard.ts` 新增 `getMenuItems`/`handleMenuKeyDown`/`syncRovingTabIndex`。
- [x] 2.2 `AddLayerMenu` 增加 `role="menu"`/`aria-label` 与菜单项 `role="menuitem"`，接入共享键盘与 roving 防线，焦点可见样式使用主题 token。
- [x] 2.3 `LogViewer` 右键菜单复用共享 helper 与 roving；`HighlightColorMenu` 子菜单/色块补 `menu`/`menuitem` 语义；`InspectorPanel` 触发按钮补 `aria-haspopup="menu"`/`aria-expanded` 与可访问名称。

## 3. 验证

- [x] 3.1 目标测试先红后绿；扩充 `LogViewer.contextMenu.test.tsx`、`HighlightColorMenu.test.tsx` 同族看护。
- [x] 3.2 前端 `npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run protocol:check`、`npm run build`、`npm test` 通过。
- [x] 3.3 E2E `test_analysis_workflow.py` 补齐菜单 ARIA/方向键 roving 与浅色主题断言并本地运行通过。
- [x] 3.4 `openspec-cn validate fix-add-layer-menu-aria --strict` 通过并归档主规范。
- [x] 3.5 推送分支、PR CI 与 light E2E 全绿后合并。

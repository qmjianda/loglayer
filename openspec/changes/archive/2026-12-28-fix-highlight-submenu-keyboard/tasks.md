# Tasks

## 1. 复现（红）

- [x] 1.1 `HighlightColorMenu.test.tsx`：ArrowRight 展开聚焦首色块 + ArrowLeft 收起归还触发项、Enter/Space 展开、Escape 仅收起子菜单（旧实现 4 failed 先红）。
- [x] 1.2 `LogViewer.contextMenu.test.tsx`：右键菜单内 ArrowRight/ArrowLeft/Escape 逐层收口且 document 捕获监听未收到子菜单 Escape（旧实现先红）。

## 2. 实现

- [x] 2.1 `HighlightColorMenu` 触发项 `ArrowRight`/`ArrowLeft`/`Enter`/`Space` 层次开合与焦点移入首个子项（共享 `getMenuItems`）。
- [x] 2.2 子菜单 `ArrowLeft`/`Escape` 收起并归还触发项焦点；展开期间 `window` 捕获阶段消费 Escape，避免父级 document 捕获关闭整棵菜单。

## 3. 验证

- [x] 3.1 目标组件/集成测试先红后绿（5 failed → 23 passed）。
- [x] 3.2 前端 `npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run protocol:check`、`npm run build`、`npm test` 通过。
- [x] 3.3 E2E `tests/e2e/test_analysis_workflow.py::test_highlight_submenu_hierarchical_keyboard` 真实浏览器验证并本地运行通过。
- [x] 3.4 `openspec-cn validate fix-highlight-submenu-keyboard --strict` 通过并归档主规范。
- [x] 3.5 推送分支、PR CI 与 light E2E 全绿后合并。

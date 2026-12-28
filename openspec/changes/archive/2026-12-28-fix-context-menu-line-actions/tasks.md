# Tasks

## 1. 复现（红）

- [x] 1.1 `LogViewer.contextMenu.test.tsx`：空白区域无选区不打开菜单、骨架行不触发书签、过滤视图物理行号、选区/JSON 语义用例在旧实现先红。
- [x] 1.2 `LogViewerOverlays.test.tsx`：未解析行隐藏行操作/JSON 展开、非 JSON 行不因选中 JSON 展开用例先红。
- [x] 1.3 `useBookmarks.test.tsx`：非法行索引不触发 RPC/不污染乐观状态用例先红。

## 2. 实现

- [x] 2.1 `LogViewer.handleContextMenu` 仅在存在已解析行或选区时打开菜单，`lineIndex` 只对已解析行写入。
- [x] 2.2 `LogViewerOverlays` 通过 `contextLine` 仅在行已解析时渲染行操作与 JSON 展开，移除 `lineIndex!` 兜底，JSON 判定改用行内容。
- [x] 2.3 `useBookmarks` 增加共享 `isValidLineIndex` 守卫 `toggle`/`updateComment`/`jumpTo`。

## 3. 验证

- [x] 3.1 目标测试先红（6 failed / 20 passed）后绿（3 文件 26 passed）。
- [x] 3.2 前端 `npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run protocol:check`、`npm run build`、`npm test` 通过。
- [x] 3.3 `openspec-cn validate fix-context-menu-line-actions --strict` 通过并归档主规范。
- [x] 3.4 扩展 light E2E `test_analysis_workflow.py`（空白区域无菜单、浅色主题右键菜单对比度）。
- [x] 3.5 推送分支、PR CI 与 light E2E 全绿后合并。

# Tasks

## 1. 复现（红）

- [x] 1.1 `LogViewer.contextMenu.test.tsx`：Escape 归还触发焦点、无预置焦点退回日志视图容器、Tab/Shift+Tab 循环含高亮色板子项用例在旧实现先红。
- [x] 1.2 `AddLayerMenu.test.tsx`：关闭归还焦点与 Tab 循环、删除预设按钮名称/焦点可见用例在旧实现先红。
- [x] 1.3 `InspectorBookmarks.test.tsx` 与 `hoverActionGuard.test.ts`：删除书签按钮焦点可见及全源码悬停控件契约在旧实现先红。
- [x] 1.4 `keyboard.test.ts`：`getFocusableElements`/`trapTabFocus` 共享契约（旧实现缺失）。

## 2. 实现

- [x] 2.1 新增 `hooks/useFocusReturn.ts` 并在右键菜单（拆出条件挂载 `ContextMenuPopup`）与 `AddLayerMenu` 接入。
- [x] 2.2 `utils/keyboard.ts` 新增 `getFocusableElements`/`trapTabFocus`，接入右键菜单与 `AddLayerMenu`；`LogViewer` 容器加 `tabIndex={-1}` 作为 fallback。
- [x] 2.3 5 处悬停显隐按钮补 `focus-visible:opacity-100`；AddLayerMenu 删除预设补 `aria-label`；新增 `hoverActionGuard.test.ts`。

## 3. 验证

- [x] 3.1 目标测试先红（10 failed / 61 passed）后绿（7 文件 71 passed）。
- [x] 3.2 前端 `npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run protocol:check`、`npm run build`、`npm test` 通过。
- [x] 3.3 `openspec-cn validate fix-menu-focus-hover-a11y --strict` 通过并归档主规范。
- [x] 3.4 扩展 light E2E `test_analysis_workflow.py`（右键菜单 Tab 陷阱 + Escape 焦点归还）。
- [x] 3.5 推送分支、PR CI 与 light E2E 全绿后合并。

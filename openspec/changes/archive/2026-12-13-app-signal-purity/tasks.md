# Tasks

## 1. 验收测试（先红）

- [x] 1.1 新增 `frontend/src/hooks/useFileManagement.test.tsx`：`mergeFileLoaded` 对已有打开文件更新元数据、保持顺序、不修改原数组。
- [x] 1.2 同文件：关闭文件与未知非 CLI 文件返回原数组；CLI 未知文件追加。
- [x] 1.3 同文件：StrictMode 下 `applyFileLoaded` 为 CLI 文件只产生一个条目，并写入 bridged count、激活文件。
- [x] 1.4 同文件：关闭文件的迟到信号返回 false，文件列表不变、不写 bridged count、不激活。
- [x] 1.5 运行 `npx vitest run frontend/src/hooks/useFileManagement.test.tsx` 确认失败（红，9 failed）。

## 2. 实现

- [x] 2.1 `useFileManagement.ts` 抽出纯函数 `mergeFileLoaded(prev, fileId, info)`。
- [x] 2.2 新增 `applyFileLoaded` 动作：接受判断 → 纯更新器 → 更新器外副作用；加入返回值类型。
- [x] 2.3 `App.tsx` 的 `onFileLoaded` 改为调用 `applyFileLoaded`，false 时提前 return，移除 updater 内的 `setBridgedCount`/`setTimeout`。
- [x] 2.4 运行 `useFileManagement.test.tsx` 转绿（9 passed）。

## 3. 验证

- [x] 3.1 `npx tsc --noEmit`
- [x] 3.2 `npm run lint`
- [x] 3.3 `npm run format:check`
- [x] 3.4 `npm test` 全绿（67 files / 358 tests，260.82s）
- [x] 3.5 `npm run e2e` 保持 58 passed / 5 deselected（229.82s）
- [x] 3.6 手动或 e2e 验证：打开文件、关闭后迟到信号、工作区恢复/重开（58 例覆盖）

## 4. 文档与收尾

- [x] 4.1 勾选任务并运行 `openspec-cn validate app-signal-purity --strict`
- [x] 4.2 归档变更

# Proposal

## Why

`App.tsx` 的 `onFileLoaded` 在 `setFiles(prev => ...)` 更新器内部写模块级缓存（`setBridgedCount`）并用 `setTimeout` 调度激活文件。React StrictMode/并发渲染会重放更新器，副作用因此可能执行两次；迟到信号与关闭文件之间也存在激活顺序竞态。当前没有针对该链路的单测。

## What Changes

- 在 `useFileManagement` 中新增纯函数 `mergeFileLoaded(prev, fileId, info)`，只负责计算下一个文件列表。
- 新增 `applyFileLoaded(fileId, info)` 动作：先判断文件是否仍应打开，再调用纯更新器，最后在更新器之外执行 `setBridgedCount` 与激活。
- `App.tsx` 的 `onFileLoaded` 改为调用 `applyFileLoaded`；返回 false 时直接忽略，不再执行 `triggerUpdate`/`markFileLoaded`/最近文件/统计刷新等后续副作用。
- 关闭文件（`wasOpen === false`）的迟到 `fileLoaded` 被忽略；CLI 文件（`cli-` 前缀）不在列表时仍可加入并激活。
- 新增 `frontend/src/hooks/useFileManagement.test.ts`，覆盖纯函数与 StrictMode/关闭/CLI/已有文件场景。

## Capabilities

### New Capabilities

（无）

### Modified Capabilities

- `app-orchestration-structure`: 新增“fileLoaded 信号处理保持纯状态更新”的行为要求。

## Impact

- `frontend/src/hooks/useFileManagement.ts`
- `frontend/src/App.tsx`
- 新增 `frontend/src/hooks/useFileManagement.test.ts`
- 不改变后端协议、文件列表数据结构或现有 e2e 交互

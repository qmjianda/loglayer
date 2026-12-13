# Proposal

## Why

`app-signal-purity` 为关闭文件的迟到 `fileLoaded` 增加了“`wasOpen === false` 即忽略”的守卫。但重新打开文件时，`handleFileActivate` 先 `setFiles(wasOpen=true)` 再调用 `openFile`；如果后端 `fileLoaded` 在 React 提交这次状态更新之前到达，`applyFileLoaded` 从 `filesRef` 读到的仍是 `wasOpen=false`，会误把合法的重新打开信号丢弃。e2e 的“工作区搜索打开文件并跳转”在整套运行时偶发该竞态；单独跑通过，属于间歇性失败。

## What Changes

- `useFileManagement` 增加同步的 `openingFileIdsRef`：在 `handleFileActivate` / `addNewFiles` 调用 `openFile` 前标记，在 `applyFileLoaded` 接受、`markFileLoaded`、关闭或打开失败时清除。
- `applyFileLoaded` 在 `wasOpen === false` 或文件不在列表时，若该 id 正在打开，则允许合并/追加，不再被关闭守卫丢弃。
- `mergeFileLoaded` 增加 `allow_append` 参数，允许“正在打开”的未知文件追加；CLI 仍默认允许。
- 新增单测覆盖“同一 act 内先 handleFileActivate、后 applyFileLoaded”的竞态。

## Capabilities

### New Capabilities

（无）

### Modified Capabilities

- `app-orchestration-structure`: 补充“重新打开/新建文件的 fileLoaded 不得被关闭守卫丢弃”的行为要求。

## Impact

- `frontend/src/hooks/useFileManagement.ts`
- `frontend/src/hooks/useFileManagement.test.tsx`
- 不影响 `app-signal-purity` 已归档的关闭文件忽略行为

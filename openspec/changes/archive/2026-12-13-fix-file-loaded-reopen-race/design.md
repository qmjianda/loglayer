# Design

## Context

`applyFileLoaded` 用 `filesRef.current`（最近一次已提交渲染）判断文件是否仍应打开。`handleFileActivate` 的 `setFiles(wasOpen=true)` 是异步提交；后端 `openFile` 的响应可能在同一渲染周期前返回。两者之间的窗口会让“重新打开”被误判为“关闭文件的迟到信号”。

`addNewFiles` 同样先 `setFiles([...newFiles])` 再 `openFile`；若 `fileLoaded` 早于提交，`mergeFileLoaded` 会因“未知非 CLI 文件”返回原数组。

## Decisions

1. **用同步 ref 标记“正在打开”**
   - `openingFileIdsRef: Set<string>` 在 `handleFileActivate` / `addNewFiles` 调用 `openFile` 前同步 add，不依赖 React 提交。
   - `applyFileLoaded` 读到 `wasOpen=false` 或未知文件时，若 `openingFileIdsRef.has(fileId)` 则允许继续。
   - 接受后、`markFileLoaded`、关闭、打开失败时 delete，避免标记泄漏。

2. **`mergeFileLoaded` 增加 `allow_append`**
   - 纯函数仍不读 ref；由 `applyFileLoaded` 传入 `isCli || opening`。
   - 未知非 CLI 且未在打开时返回原数组，保持关闭守卫。

3. **不改变显式关闭后的忽略行为**
   - 没有打开请求时 `openingFileIdsRef` 不含该 id，关闭文件的迟到信号仍被忽略。

## Test Strategy

- `useFileManagement.test.tsx` 新增：
  1. 同一 `act` 内先 `handleFileActivate('f1')`（closed file）再 `applyFileLoaded('f1')`，断言接受、`wasOpen=true`、count 写入、激活。
  2. 同一 `act` 内先 `addNewFiles([...])` 再 `applyFileLoaded` 新 id，断言只产生一个条目。
  3. 现有“关闭文件迟到信号忽略”用例保持绿。
- `npm test`、`tsc`/`lint`/`format:check`、e2e 58 例回归。

## Risks / Trade-offs

- **ref 泄漏**：打开失败/关闭/加载完成均清理；若后端永不回 `fileLoaded`，该 id 会短暂留在 set 中，后续同 id 的关闭信号仍会被当作“正在打开”。`handleFileClosed`/`handleFileRemove` 清理可覆盖用户主动关闭。
- **并发打开同一文件**：多次 `handleFileActivate` 只 add 一次 set，幂等。

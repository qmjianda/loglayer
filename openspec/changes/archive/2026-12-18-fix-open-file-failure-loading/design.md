# Design

## Context

`reopenFileForRecovery` 已正确处理 `openFile` 返回 false/抛错并清理 loading，但手动打开新文件与激活历史文件的路径遗漏了 `loadingFileIds` 清理，导致骨架屏永久停留。CI 的 e2e 打开文件偶发超时也暴露了失败路径缺少确定性收尾。

## Decisions

- 抽出 `clearFileLoading`（同步 `openingFileIdsRef.delete` + 函数式 `setLoadingFileIds(removeFromSet)`）统一语义。
- `handleOpenFileByPath` 经 `addNewFiles` 同时处理 `then(!ok)` 与 `catch`，记录 `logger.error` 并清理 loading。
- `handleFileActivate` 的 `catch` 同样记录并清理 loading。
- 不改变成功路径：`fileLoaded` 信号仍负责最终 `markFileLoaded`；不擅自移除文件列表条目。

## Risks

- 低风险：仅失败/异常路径新增清理与日志；成功打开流程不变。

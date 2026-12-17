# Proposal

## Why

`useFileManagement` 打开文件失败/异常时未完整清理 loading 状态：

- `handleOpenFileByPath` / `addNewFiles` 对新文件调用 `openFile` 仅挂 `.catch` 删除 `openingFileIdsRef`，且未处理 Promise resolve `false`；`loadingFileIds` 永远保留 → 面板永久显示加载骨架/索引态，用户无法恢复；
- `handleFileActivate` 的 `.catch` 只删除 `openingFileIdsRef`，同样遗留 `loadingFileIds`。

## What Changes

- 新增 `clearFileLoading(fileId)` 统一清理 `openingFileIdsRef` 与 `loadingFileIds`。
- `handleFileActivate`、`addNewFiles`（`handleOpenFileByPath` 路径）在 `openFile` 返回 `false` 或 reject 时记录错误并清理 loading。
- 补 3 个失败路径回归测试（reject/false/reject）。

## Capabilities

### Modified Capabilities

- `file-activation-resilience`：补充手动打开文件失败/异常时 loading 状态清理契约。

## Impact

- 前端：`frontend/src/hooks/useFileManagement.ts`、`useFileManagement.test.tsx`。

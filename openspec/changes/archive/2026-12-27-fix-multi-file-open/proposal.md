# Proposal

## Why

`addNewFiles(incomingFiles, autoActivateFirst)` 用于多文件选择（`<input type="file" multiple>`）、文件夹上传、多文件拖拽与原生多选（`selectFiles`）。所有新增文件都写入 `files` 且 `wasOpen: true`，`EditorArea` 会为每个 `wasOpen !== false` 的文件创建日志面板；但原实现仅在 `if (autoActivateFirst)` 分支里对 `newFiles[0]` 调用 `requestBackendOpen` 并加入 `loadingFileIds`。

其余文件既没有后端 `open_file` 会话也不处于 loading：面板无 loading 骨架、无会话、无 `fileLoaded` 事件，lineCount 恒为 0，表现为永久空视图且不会自动加载，直到用户手动从侧栏重新激活。多文件批量打开/文件夹导入功能实际只打开第一个文件。

先红：新增 `useFileManagement.test.tsx` 测试 `addNewFiles` 传入 3 个文件；初始 `openFile` 只被调用 1 次（期望 3 次），其余文件未进入 `loadingFileIds`。

## What Changes

- `addNewFiles` 对所有新增文件统一登记 `openingFileIdsRef` 与 `loadingFileIds`，逐个发起 `requestBackendOpen`（保持数组顺序），`autoActivateFirst` 仅控制是否把第一个设为激活文件。
- 每个文件独立处理打开结果：成功等待 `fileLoaded` 完成；普通失败仅 `clearFileLoading(file.id)` 并记录日志，不影响其他文件；`inspection` 非法日志从文件列表移除该条、按需恢复首个文件的旧激活项并暴露 `invalidLogFile`。
- 新增两个前端测试：多文件全部 `openFile` + 全部 loading + 仅激活第一个；非首个文件普通失败只清理自身 loading、其余保持 loading。

## Capabilities

### Modified Capabilities

- `file-activation-resilience`：批量新增的多个 `wasOpen` 文件必须全部发起后端打开并进入 loading，仅第一个按参数激活；单个失败不影响其他文件。

## Impact

- 前端：`frontend/src/hooks/useFileManagement.ts`、`frontend/src/hooks/useFileManagement.test.tsx`
- 无协议/Rust 变化、不改版本号。

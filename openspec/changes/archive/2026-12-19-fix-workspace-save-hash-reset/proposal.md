# Proposal

## Why

`useWorkspaceConfig` 用 `lastSavedHashRef` 跳过重复保存，但切换工作区时未重置该哈希：

- 工作区 A 恢复会话后，哈希记录为 A 的 `files + activeFilePath`；
- 切换到无保存会话的工作区 B（如父/子目录工作区，共享同一文件绝对路径）后，用户打开同一文件产生相同会话哈希；
- `saveConfig` 误判为“无变化”直接返回 true，不调用 `saveWorkspaceConfig`，导致 B 的会话永远不写入磁盘，刷新/重开 B 丢失文件历史与图层。

先红测试复现：A=`/project` 恢复 `sub/app.log`，切到 B=`/project/sub` 后打开同一文件调用 `saveConfig()` 返回 true 但 `saveWorkspaceConfig` 调用次数为 0。

## What Changes

- 在 `workspaceRoot?.path` 变化触发的自动加载/重置 effect 开头将 `lastSavedHashRef.current` 置空，随后若恢复成功由 `loadConfig` 写入新工作区哈希；无配置/切换时保持空哈希以确保首次保存必落盘。
- 新增 `useWorkspaceConfig.restore.test.ts` 跨工作区相同会话哈希保存回归测试。

## Capabilities

### Modified Capabilities

- `workspace-persistence`：切换工作区必须重置会话保存哈希，不能沿用上一工作区比较基线。

## Impact

- 前端：`frontend/src/hooks/useWorkspaceConfig.ts`、`frontend/src/hooks/useWorkspaceConfig.restore.test.ts`；不改变保存内容格式与恢复流程。

# Proposal

## Why

后端重启或 WebSocket 断开后，前端仍保留打开文件、标签、图层与搜索状态，但后端会话已丢失：请求读写/过滤均失败，用户必须手动重新打开每个文件。需要一个轻量客户端对账恢复流程，不引入后端会话持久化大改。

## What Changes

- 后端新增 `GET /api/open_files` 返回当前会话 file_id 列表；WebBridge 记录是否曾成功连接，重连成功时触发 `reconnected` 本地信号（首次连接不触发）。
- 新增 `useBackendRecovery`：重连时查询后端已打开文件，仅对前端打开但后端缺失的文件以原 fileId/path 重新 `open_file`；并发重连去重，失败清理恢复标记以便下次重连重试，不重开已关闭/历史文件。
- 通过 `useFileManagement.reopenFileForRecovery` 标记 loading/清 bridged count 并调用 openFile；文件 `fileLoaded` 后按前端当前图层与 per-tab 搜索状态调用 `syncAll` 恢复过滤/高亮，loading 由既有 fileLoaded 流程清除，滚动位置/当前状态保持。
- 新增后端端点测试、bridge_client 重连信号测试、recovery hook 单测；新增 E2E 重启后端自动恢复打开文件/过滤状态。

## Capabilities

### New Capabilities

- `ws-reconnect-recovery`: WebSocket 重连后的前端会话对账与恢复。

### Modified Capabilities

（无）

## Impact

- 后端：`backend/loglayer/bridge/file_bridge.py`、`backend/loglayer/cli.py`
- 前端：`frontend/src/bridge_client.ts`、`frontend/src/types.ts`、`frontend/src/hooks/useBackendRecovery.ts`、`frontend/src/hooks/useFileManagement.ts`、`frontend/src/App.tsx`
- 测试：后端端点测试、前端 hook/bridge 测试、E2E 重连恢复用例

# Proposal

## Why

`sync_decorations` 是唯一未持有 `session.read_lock` 的图层同步入口：它读取并替换 `session.layers`/`rendering_instances`、清理渲染缓存、发射刷新信号并启动 `StatsWorker`。并发 `close_file` 与它交叉时，`close_file` 可先完成并关闭会话/文件句柄，随后 `sync_decorations` 继续向已关闭 session 写回状态并启动统计 worker（该 worker 已脱离 `_sessions`，不会被关闭流程退役，且可能发出关闭后的 `statsFinished`）。

确定性并发测试修复前复现：同步线程在 `_emit_refresh_signal` 屏障暂停时，`close_file` 在 0.3s 内提前完成；修复后 `close_file` 被会话读锁阻塞至同步临界区结束。

## What Changes

- `sync_decorations` 在 `session.read_lock` 内执行，并在锁内校验 `session.closed` 与会话仍为当前 `_sessions[file_id]`；实际同步逻辑提取为 `_sync_decorations_locked(session, layers_json)`。
- 保持既有非法 payload 原子性、旧 stats worker 退役与刷新信号行为不变。
- 新增 `tests/integration/test_sync_decorations_close_race.py` 确定性并发回归。

## Capabilities

### Modified Capabilities

- `stats-worker-lifecycle`：补充 `sync_decorations` 与 `close_file` 串行化，禁止关闭后写回/启动 worker。

## Impact

- 后端：`backend/loglayer/bridge/file_bridge.py`、`tests/integration/test_sync_decorations_close_race.py`；无接口/前端行为改动。

# Proposal

## Why

`/api/diagnostics`（DebugOverlay 每 3 秒轮询）在 `FileBridge.get_diagnostics` 中直接遍历 `self._sessions.items()` 并重复读取会话属性：

- FastAPI 同步端点在多线程执行，并发打开/关闭文件会修改 `_sessions`，迭代中抛 `RuntimeError: dictionary changed size during iteration`，诊断接口返回 500；
- `len(session.search_matches) if session.search_matches is not None else 0` 二次读取属性，管线线程在判断后将其置空时抛 `TypeError: object of type 'NoneType' has no len()`；
- 返回的 `worker.timing` 直接引用 worker 线程持续写入的字典，`json.dumps` 期间并发加键可能抛错。

## What Changes

- `get_diagnostics` 先 `list(self._sessions.items())` 取会话表快照，再逐会话在 `read_lock` 内将 `search_matches`/`visible_indices` 等属性一次性读入局部变量，并复制 `timing` 字典后再序列化。
- 新增 `tests/unit/test_diagnostics_snapshot.py`，用确定性可控的“遍历中删除会话”“二次读取属性置空”场景覆盖并发竞态。

## Capabilities

### Modified Capabilities

- `observability`：补充诊断接口并发安全快照契约。

## Impact

- 后端：`backend/loglayer/bridge/file_bridge.py`、`tests/unit/test_diagnostics_snapshot.py`。

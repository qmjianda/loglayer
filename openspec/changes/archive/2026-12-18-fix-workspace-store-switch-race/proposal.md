# Proposal

## Why

第 44 轮用 `_workspace_lock` 修复了 `open_file` 与并发 `set_workspace_dir` 的 SQLite cache 竞态，但工作区统一存储（`workspace.db`）API 仍存在同类竞态：

- `get/set_workspace_state`、`get/set_workspace_files`、`remove_workspace_file`、`save/load_workspace_config`、书签持久化/恢复均在 `_current_workspace_store()` 返回 store 后于锁外调用 `store.get/put`；
- 并发 `set_workspace_dir` 会关闭旧 `WorkspaceStore` 连接并置空，旧 store 方法随后执行抛 `'NoneType' object has no attribute 'execute'`，写操作返回 False、布局/设置/书签/文件历史丢失；
- `_get_workspace_store()` 自身也无锁，并发首次访问可能创建多个 store 实例泄漏连接。

## What Changes

- 将 `_get_workspace_store`/`_current_workspace_store` 纳入 `_workspace_lock`；所有工作区统一存储读写方法在整个“取 store + 操作”期间持有同一可重入锁；
- 覆盖 `file_bridge.py` 的 workspace KV/files/config API、被替换文件书签归档，以及 `search_mixin.py` 的书签持久化/恢复；
- 新增确定性并发回归测试：写 KV 期间另一线程调用 `set_workspace_dir`，修复前写返回 False 且日志 `NoneType.execute`，修复后写入成功、切换完成且数据可回读。

## Capabilities

### Modified Capabilities

- `file-history-persistence`：补充工作区统一存储 API 与并发工作区切换的串行化契约。

## Impact

- 后端：`backend/loglayer/bridge/file_bridge.py`、`backend/loglayer/search_mixin.py`、`tests/integration/test_workspace_store_race.py`。

# Proposal

## Why

E2E `open_file_via_picker` 偶发超时根因定位：前端自动保存/布局保存会以回退配置路径（如文件父目录）调用工作区写接口，后端 `_current_workspace_store(folder_path)` 触发 `set_workspace_dir`；若此时另一个请求线程正在 `open_file` 中查询 SQLite 缓存：

- `set_workspace_dir` 关闭 `self._cache` 并置空后重建，无任何同步；
- `open_file` 线程持有的旧缓存连接被关闭（`_conn=None`），`get_offsets` 内部抛 `'NoneType' object has no attribute 'execute'`，被外层捕获返回 False；
- 前端记录 `[useFileManagement] Failed to open file`，第二文件面板永不 ready，`wait_for_active_file` 60s 超时（本轮 CI 日志 frontend_errors 与确定性复现完全一致）。

## What Changes

- `FileBridge` 增加 `_workspace_lock`（RLock），串行化工作区/缓存生命周期与缓存读取。
- `set_workspace_dir` 与 `_ensure_cache` 全程持锁；`open_file` 在锁内完成工作区初始化、编码后更新元数据与 `get_offsets` 缓存查询，避免并发切换关闭正在使用的缓存连接。
- 新增确定性并发回归测试：在 `get_offsets` 执行期间由另一线程触发 `set_workspace_dir`，修复前 open_file 返回 False 并报 `NoneType.execute`，修复后成功打开且切换最终完成。

## Capabilities

### Modified Capabilities

- `index-cache-consistency`：补充工作区切换与 open_file 缓存读取的并发串行化契约。

## Impact

- 后端：`backend/loglayer/bridge/file_bridge.py`、`tests/integration/test_open_file_workspace_race.py`。

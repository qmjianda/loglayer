# Tasks

## 1. 验收测试（先红）

- [x] 1.1 后端 `tests/integration/test_open_files_api.py`：`/api/open_files` 返回当前会话 id，关闭后移除。
- [x] 1.2 前端 `bridge_client.reconnect.test.ts`：首次连接不触发 `reconnected`，断线重连成功触发一次；`get_open_file_ids` 解析响应。
- [x] 1.3 前端 `useBackendRecovery.test.ts`：仅重开缺失的打开文件；`fileLoaded` 后按当前图层/搜索同步；已有会话/失败重试/关闭文件/信号清理。
- [x] 1.4 运行目标测试确认失败（红）。

## 2. 实现

- [x] 2.1 后端 `FileBridge.get_open_file_ids` 与 `GET /api/open_files`；前端桥接方法与 `reconnected` 本地信号、`getOpenFileIds` 导出。
- [x] 2.2 `useBackendRecovery` hook + `useFileManagement.reopenFileForRecovery` + App 接线（加载状态、fileLoaded 后 syncAll）。
- [x] 2.3 保持关闭/历史文件与现有恢复流程不受影响；并发重连去重。

## 3. 验证与收尾

- [x] 3.1 目标测试先红后绿；后端全量 pytest 连续两次、ruff；前端全量 npm test、tsc/lint/format/build
- [x] 3.2 新增 E2E `test_reconnect_recovery.py` 重启后端验证标签/日志/过滤恢复，目标用例通过
- [x] 3.3 `openspec-cn validate ws-reconnect-recovery --strict` 并归档

# ws-reconnect-recovery Specification

## Purpose
WebSocket 重连成功后，前端通过 `GET /api/open_files` 对账后端会话，仅重开缺失的打开文件，并在 fileLoaded 后按当前图层与 per-tab 搜索配置 syncAll 恢复过滤/高亮，同时保持前端标签、激活文件与滚动状态。

## Requirements

### Requirement: 后端报告当前打开文件

后端 SHALL 提供 `GET /api/open_files` 返回 `{"file_ids": [...]}`，列出当前未关闭会话的 file_id；关闭文件后 MUST 不再包含。

#### Scenario: 查询打开文件

- **WHEN** 后端有会话 a 与 b，关闭 a 后请求 `/api/open_files`
- **THEN** 返回 `{"file_ids": ["b"]}`

### Requirement: 重连成功信号

WebBridge SHALL 仅在曾成功连接后再次连接成功时触发 `reconnected` 信号；首次连接 MUST 不触发；前端 helper `getOpenFileIds` 请求 `/api/open_files` 并返回字符串数组，失败返回 null。

#### Scenario: 首次连接

- **WHEN** WebBridge 首次 onopen
- **THEN** 不触发 `reconnected`

#### Scenario: 断线后重连

- **WHEN** 连接关闭后重试成功 onopen
- **THEN** 触发一次 `reconnected`

### Requirement: 重连后对账恢复打开文件

重连时前端 SHALL 查询后端已打开 file_id，只对 `wasOpen !== false` 且有 path、且后端缺失的文件以原 fileId/path 调用 `open_file`；已有会话与历史/关闭文件 MUST 不重开。重开失败 MUST 清理恢复标记并允许下次重连重试；并发重连去重。文件 `fileLoaded` 后 MUST 以当前图层与对应面板的搜索配置调用 `syncAll` 恢复后端过滤/高亮，并保持前端文件列表、激活文件、标签与滚动状态。

#### Scenario: 后端重启后恢复

- **WHEN** 前端打开 a.log（带图层/搜索），后端重启后 WebSocket 重连成功
- **THEN** 前端重开 a.log，fileLoaded 后同步图层与搜索，视图恢复过滤/高亮且标签仍在

#### Scenario: 后端会话仍存在

- **WHEN** 后端仍包含该 file_id
- **THEN** 不调用 open_file 与 syncAll

#### Scenario: 重开失败重试

- **WHEN** 首次重连 reopen 返回 false
- **THEN** 不影响其他文件，下次重连仍会重试该文件

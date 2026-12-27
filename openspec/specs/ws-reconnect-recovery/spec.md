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

### Requirement: WebSocket 建连超时继续自动重连

RPC 客户端建连（含首次连接与断线后的重连尝试）超过 `connectionTimeoutMs` 时 MUST 视为连接丢失：拒绝本次建连等待并携带 `connection_lost` 分类，关闭超时 socket，清理在途请求；在未手动关闭且启用自动重连且未超过重连次数上限时 MUST 调度下一次重连并使连接状态进入 `reconnecting`，MUST NOT 停留在 `connecting`/`reconnecting` 而不再重试。重连 socket 再次超时 MUST 继续后续重连直到达到上限后转为 `disconnected`。手动关闭后超时回调 MUST 保持 `disconnected` 且不调度重连。

#### Scenario: 首次建连超时后继续重连

- **WHEN** 客户端发起请求触发建连，`connectionTimeoutMs` 到期时 socket 仍未打开
- **THEN** 请求以 `connection_lost` 拒绝且超时 socket 被关闭
- **AND** 连接状态变为 `reconnecting`，经过重连基础延迟后创建新的 socket 尝试连接

#### Scenario: 重连尝试再次超时

- **WHEN** 断线后创建的重连 socket 也未在超时时间内打开
- **THEN** 状态保持 `reconnecting` 并按退避延迟继续创建下一次重连 socket
- **AND** 达到 `maxReconnectAttempts` 后才转为 `disconnected`

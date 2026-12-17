# Spec Delta

## ADDED Requirements

### Requirement: CLI 文件与文件夹路径参数生效

系统 SHALL 在 `loglayer <paths...>` 启动时处理全部文件与文件夹路径：文件打开为标签页、文件夹设为当前工作区；相对路径按 CLI 调用进程当前目录归一化；不存在的路径或不在允许根目录内的路径 MUST 输出提示且不阻塞其余合法路径。已有 LogLayer 实例运行时，新 CLI 进程 SHALL 将路径转发给运行中实例生效，而不是静默忽略。

#### Scenario: 新实例打开单个或多个文件

- **WHEN** 用户运行 `loglayer a.log b.log`
- **THEN** 两个文件全部被打开为后端会话并显示在编辑器标签中
- **AND** 相对路径按调用时工作目录解析为绝对路径

#### Scenario: 文件夹参数设为工作区

- **WHEN** 用户运行 `loglayer /path/to/workspace`
- **THEN** 前端工作区根目录切换为该文件夹
- **AND** 后端缓存/工作区存储切换到该目录

#### Scenario: 已有实例转发路径

- **WHEN** LogLayer 已在目标端口运行且用户再次执行 `loglayer file.log`
- **THEN** 新 CLI 进程把文件路径转发给运行中实例并打开该文件
- **AND** 若运行中实例已有前端连接则立即生效，否则在前端就绪时生效

#### Scenario: 缺失或不允许路径提示

- **WHEN** 路径不存在或超出 `--allowed-root`
- **THEN** 输出明确错误提示
- **AND** 其余合法路径仍正常打开

### Requirement: 启动就绪握手不丢失 CLI 路径事件

系统 SHALL 保证新实例启动时 CLI 路径在浏览器前端就绪后只应用一次，且前端 MUST 在 WebSocket 连接建立后再通知后端就绪，避免 `fileLoaded` / `workspaceOpened` 广播丢失；页面刷新 MUST NOT 重复打开已消费的 CLI 路径。

#### Scenario: 首次就绪消费待处理路径

- **WHEN** 新实例以文件/文件夹路径启动且前端首次调用 `/api/ready`
- **THEN** 待处理路径被应用并广播打开事件
- **AND** 再次调用 `/api/ready`（如页面刷新）不再重复应用

#### Scenario: WebSocket 建立后再就绪

- **WHEN** 前端初始化桥接并通知后端就绪
- **THEN** `ready()` 等待 WebSocket 打开（超时兜底）后再请求 `/api/ready`
- **AND** 后端随后广播的文件/工作区事件可被前端收到

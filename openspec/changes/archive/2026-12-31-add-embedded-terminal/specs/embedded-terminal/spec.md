# Spec Delta

## ADDED Requirements

### Requirement: PTY 终端会话与 `/terminal/ws` 帧协议

宿主启用终端后 MUST 提供 `GET /terminal/ws` WebSocket 端点：握手查询参数支持可选 `cwd`、`cols`、`rows`（非法或缺失时回退默认值并限制行列范围）；握手成功后 MUST 启动一个独立 PTY shell 会话（Unix 优先 `$SHELL` 回退 `/bin/sh`，Windows 使用系统 shell），cwd 不存在时回退到宿主默认目录，并向客户端发送 JSON 文本控制帧 `ready`（含 `sessionId` 与 `shell`）。服务端 MUST 以二进制帧发送 PTY 原始输出字节，以 JSON 文本帧发送控制消息（`ready`、`exit` 含退出码）；客户端 MUST 以二进制帧发送输入字节、以 JSON 文本帧发送 `resize`（`cols`/`rows`）。终端流量 MUST 走独立端点与独立会话管理，MUST NOT 经过 `WorkspaceHost` 命令队列、工作区 revision、工作区状态或 `RpcCommand` 协议。

#### Scenario: 建立会话并可交互输入输出

- **WHEN** 以 `--allow-terminal` 启动宿主，客户端连接 `/terminal/ws` 并收到 `ready`
- **THEN** 客户端发送二进制输入 `echo hello\r\n` 后能从二进制输出帧中读到 `hello`
- **AND** 发送 `resize` 控制帧后会话调用 PTY resize 成功且不中断输出

#### Scenario: shell 退出时通知退出码

- **WHEN** 客户端在会话中输入退出命令（如 `exit 7\r\n`）使 shell 结束
- **THEN** 服务端发送包含退出码的 JSON `exit` 控制帧并关闭连接

#### Scenario: 非法行列与 cwd 安全回退

- **WHEN** 握手携带 `cols=0&rows=99999` 或不存在的 `cwd`
- **THEN** 服务端将行列钳制到允许范围、cwd 回退到默认目录并正常建立会话，不返回 500

#### Scenario: 终端流量不改变工作区状态

- **WHEN** 终端会话收发数据并保持活动
- **THEN** 工作区 `workspace_revision`、布局/配置与实际打开文件列表不因终端流量改变

### Requirement: 终端输出流控与并发上限

宿主 MUST 对每个终端的 PTY 输出使用有界缓冲并对读取端施加背压（客户端不消费时不得无限堆积内存）；MUST 限制同时活动的终端会话数量（默认最多 4 个），达到上限的新握手 MUST 被拒绝（HTTP 429 或明确拒绝）且不得启动新 shell；MUST 限制单条输入帧大小（超限拒绝或截断，不得 OOM）。

#### Scenario: 达到并发上限拒绝新会话

- **WHEN** 已存在 4 个活动终端会话，客户端再连接 `/terminal/ws`
- **THEN** 新连接被拒绝且不创建第 5 个 shell 进程

#### Scenario: 大量输出不无限缓冲

- **WHEN** 终端内产生远超缓冲容量的连续输出而客户端暂停读取
- **THEN** 服务端在缓冲上限处阻塞 PTY 读取而非无限增长内存；客户端恢复读取后输出继续且会话不崩溃

#### Scenario: 关闭会话释放并发额度

- **WHEN** 一个达到上限前的终端连接关闭
- **THEN** 对应 shell 进程被终止且并发额度被释放，之后可建立新会话

### Requirement: 终端会话生命周期与清理

终端连接断开、客户端取消或服务端关闭时，宿主 MUST 终止对应 shell 进程（含关闭 PTY 主端以触发子进程组退出）并回收会话资源，不得遗留孤儿 shell 会话或额度泄漏；连接断开后 MUST NOT 自动保活/重连旧会话（v1 断开即销毁）。终端 MUST NOT 将输入输出、命令历史或令牌写入磁盘/日志。

#### Scenario: 断开连接清理进程与资源

- **WHEN** 客户端在 shell 运行中直接关闭 WebSocket 连接
- **THEN** 服务端快速终止该 shell 会话、释放并发额度，且后续新连接可正常建立；不产生孤儿进程

#### Scenario: 不记录终端内容

- **WHEN** 会话中执行命令并产生输出
- **THEN** 宿主日志与工作区持久化文件不包含终端输入/输出内容

### Requirement: 前端终端面板与动态加载

宿主报告 `terminalEnabled=true` 时，前端 MUST 提供打开终端的命令入口（如命令面板“新建终端”），在 dockview 中新增 `terminal` 面板并连接 `/terminal/ws`；`terminalEnabled=false` 时 MUST 隐藏/禁用终端入口且不得尝试连接。xterm.js 与 fit addon MUST 以动态导入方式按需加载，不得进入日志首屏主包；终端 MUST 跟随应用明暗主题并可自适应面板尺寸。面板断开或进程退出后 MUST 显示可重新新建会话的状态占位，不得静默失败。

#### Scenario: 启用时从命令面板打开终端

- **WHEN** 宿主 `--allow-terminal` 且前端收到 `terminalEnabled=true`
- **THEN** 命令面板出现可用的“新建终端”命令，执行后打开终端面板、建立会话，输入命令可看到输出

#### Scenario: 未启用时隐藏入口

- **WHEN** 宿主未启用终端（`terminalEnabled=false`）
- **THEN** 前端不显示/禁用“新建终端”入口，不发起 `/terminal/ws` 连接

#### Scenario: 终端模块动态加载

- **WHEN** 应用首次加载且未打开终端面板
- **THEN** xterm.js 代码位于独立异步 chunk，初始构建产物不包含终端渲染器主包

#### Scenario: 断连后显示重建占位

- **WHEN** 终端 shell 退出或 WebSocket 断开
- **THEN** 面板显示已断开/已退出状态与“新建终端”操作，点击后创建新会话

### Requirement: 布局恢复不自动拉起终端

从工作区持久化布局恢复的终端面板 MUST NOT 自动启动 shell/连接 `/terminal/ws`，MUST 显示“终端会话已结束/新建终端”占位等待用户显式操作；仅用户主动新建的终端面板才自动连接。布局持久化 MUST 仅保存面板标识/标题/非敏感参数，MUST NOT 保存终端内容或会话凭据。

#### Scenario: 刷新或切换工作区恢复终端布局

- **WHEN** 工作区布局保存了终端面板后刷新页面或重新打开工作区
- **THEN** 终端面板恢复为占位状态且没有新的 `/terminal/ws` 连接或 shell 进程
- **AND** 用户点击“新建终端”后才建立新会话

#### Scenario: 保存的布局不含终端内容

- **WHEN** 终端产生输出后工作区布局被持久化
- **THEN** 持久化布局 JSON 不包含终端输出内容与任何令牌

### Requirement: 运行能力标记

宿主 MUST 在不泄露令牌或绝对路径的前提下向已授权前端暴露终端能力标记：`/health` 与 RPC `get_platform` 的结果包含 `terminalEnabled`，其值等于当前访问策略是否允许终端（`--allow-terminal`/环境变量开启且未处于只读模式）。前端 MUST 以该标记控制入口可见性与连接尝试。

#### Scenario: 能力标记反映开关

- **WHEN** 宿主以 `--allow-terminal` 且非只读启动
- **THEN** `/health` 与 `get_platform` 返回 `terminalEnabled=true`
- **AND** 未开启或只读时返回 `terminalEnabled=false`

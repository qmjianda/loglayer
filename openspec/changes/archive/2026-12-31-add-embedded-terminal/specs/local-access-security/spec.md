# Spec Delta

## ADDED Requirements

### Requirement: 终端能力显式授权且与只读模式互斥

终端 PTY 能力 MUST 默认关闭，仅在显式提供 `--allow-terminal`（或环境变量 `LOGLAYER_ALLOW_TERMINAL` 为真值）时启用。未启用时 `GET /terminal/ws` MUST 返回 403 且不得启动任何进程；HTTP 升级前的鉴权与开关检查 MUST 先于进程创建。启用只读模式（`--read-only` 或 `LOGLAYER_READ_ONLY=1`）时终端 MUST 被禁止：同时要求 `--allow-terminal` 与只读模式的启动 MUST 以退出码 2 失败并输出可读错误，且运行时对 `/terminal/ws` 的请求 MUST 返回 403。终端不得绕过既有的令牌鉴权：配置令牌时 `/terminal/ws` 握手 MUST 校验查询参数 `token`，缺失或错误返回 401。允许根目录白名单不是 shell 沙箱，不得将其作为终端安全边界。

#### Scenario: 默认关闭拒绝终端握手

- **WHEN** 宿主未传 `--allow-terminal` 且未设置 `LOGLAYER_ALLOW_TERMINAL`，客户端连接 `/terminal/ws`
- **THEN** 响应状态码为 403 且服务端未创建 PTY/shell 进程

#### Scenario: 只读与终端开关互斥

- **WHEN** 以 `--read-only --allow-terminal`（或等价环境变量组合）启动宿主
- **THEN** 宿主以退出码 2 退出并打印冲突错误，不开始监听端口

#### Scenario: 只读模式下拒绝终端

- **WHEN** 访问策略处于只读模式且客户端连接 `/terminal/ws`
- **THEN** 响应状态码为 403 且不启动 shell

#### Scenario: 启用令牌时终端必须携带有效令牌

- **WHEN** 访问策略配置了令牌且启用了终端，客户端不带或携带错误 `token` 连接 `/terminal/ws`
- **THEN** 响应状态码为 401；携带正确令牌的连接可升级

### Requirement: WebSocket 握手 Origin 白名单校验

`/rpc` 与 `/terminal/ws` 的 WebSocket 握手在请求携带 `Origin` 头时 MUST 校验来源：仅允许 `http`/`https` 且主机与请求 `Host` 一致的同源来源，或在目标主机为回环地址时仅允许回环主机（`localhost`、`127.0.0.1`、`::1`）的来源；`Origin: null`、非 http/https、带 userinfo、主机不匹配的来源 MUST 返回 403 且不得升级。未携带 `Origin` 的非浏览器客户端保持既有令牌策略（无令牌时放行，有令牌时仍需有效 token）。该校验 MUST 同时保护既有 `/rpc` 与新增 `/terminal/ws`。

#### Scenario: 跨源网页连接被拒绝

- **WHEN** 携带 `Origin: https://evil.example` 的客户端连接 `/rpc` 或 `/terminal/ws`
- **THEN** 服务端返回 403 且不建立 WebSocket 连接

#### Scenario: 同源与回环开发来源被允许

- **WHEN** `Host` 为 `127.0.0.1:12345`，客户端携带 `Origin: http://127.0.0.1:12345` 或开发环境 `Origin: http://localhost:3000` 连接
- **THEN** Origin 校验通过并按令牌/开关规则继续处理

#### Scenario: Origin null 与非 http 来源被拒绝

- **WHEN** 客户端携带 `Origin: null` 或 `Origin: file://` 连接
- **THEN** 服务端返回 403 且不升级连接

#### Scenario: 无 Origin 的非浏览器客户端保持兼容

- **WHEN** 未携带 `Origin` 头的客户端在无令牌回环策略下连接 `/rpc`
- **THEN** 连接按既有行为成功建立

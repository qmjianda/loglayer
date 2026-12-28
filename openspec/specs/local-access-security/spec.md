# local-access-security Specification

## Purpose
为本地 LogLayer 服务提供可选的访问控制：令牌认证、允许根目录限制与只读模式，并保证浏览器前端在所有 API/WebSocket 通道自动携带凭据。

## Requirements

### Requirement: 启用令牌时 API 与 WebSocket 必须鉴权

当访问策略配置了非空令牌时，所有 `/api/*` 请求 MUST 携带有效的 `Authorization: Bearer <token>`，`/ws` WebSocket 握手 MUST 在查询参数 `token` 中提供有效令牌；缺失或错误令牌的 API 请求 MUST 返回 401，WebSocket 握手 MUST 以关闭码 1008 拒绝。`/api/version` MUST 保持公开以便 CLI 端口探测。

#### Scenario: 缺少令牌访问受保护 API

- **WHEN** 服务启用令牌 `secret-token`，客户端不带 Authorization 请求 `GET /api/encodings`
- **THEN** 响应状态码为 401，且不返回编码列表数据

#### Scenario: 携带正确令牌访问 API

- **WHEN** 服务启用令牌 `secret-token`，客户端携带 `Authorization: Bearer secret-token` 请求 `GET /api/encodings`
- **THEN** 响应状态码为 200 并返回正常数据

#### Scenario: 错误令牌的 WebSocket 被拒绝

- **WHEN** 服务启用令牌 `secret-token`，客户端连接 `/ws?token=wrong`
- **THEN** 服务端以 1008 关闭连接且不向该连接广播信号

#### Scenario: 正确令牌的 WebSocket 可连接

- **WHEN** 服务启用令牌 `secret-token`，客户端连接 `/ws?token=secret-token`
- **THEN** 连接保持打开并可接收广播信号

#### Scenario: 版本端点无需令牌

- **WHEN** 服务启用令牌，客户端不带 Authorization 请求 `GET /api/version`
- **THEN** 响应状态码为 200 且包含 `version` 字段

### Requirement: 非回环监听且未配置令牌时自动生成令牌

服务绑定非回环主机且未通过命令行或环境变量配置令牌时，启动 MUST 自动生成不可预测的随机令牌并启用鉴权，启动输出 MUST 打印带 `token` 查询参数的访问 URL；绑定回环地址（`127.0.0.1`、`localhost`、`::1`）且未配置令牌时 MUST 保持无鉴权兼容模式。显式配置的令牌优先级高于自动生成。

#### Scenario: 回环地址无令牌保持开放

- **WHEN** 以 `--host 127.0.0.1` 且未配置令牌启动
- **THEN** 生成的访问策略令牌为空，API 请求无需 Authorization 即可访问

#### Scenario: 非回环地址自动生成令牌

- **WHEN** 以 `--host 0.0.0.0` 且未配置令牌启动
- **THEN** 访问策略包含非空随机令牌，且访问 URL 带有该 token 查询参数

#### Scenario: 显式令牌优先

- **WHEN** 以 `--host 0.0.0.0 --token my-token` 启动
- **THEN** 访问策略使用 `my-token` 且不会生成新令牌

### Requirement: 允许根目录白名单限制文件系统访问

当配置了允许根目录白名单时，所有接收文件系统路径的 API（打开文件、列出目录、列出日志文件、工作区搜索根目录、导出输出路径、工作区配置/状态/文件历史路径）MUST 校验目标路径解析后的真实路径位于某个允许根目录内；越界或含符号链接逃逸的请求 MUST 返回 403。CLI 位置参数超出白名单时 MUST 跳过打开并打印错误。未配置白名单时保持原有不限制行为。

#### Scenario: 打开白名单之外的文件被拒绝

- **WHEN** 白名单为临时目录 A，客户端请求打开临时目录 B 中的日志文件
- **THEN** 响应状态码为 403，且未创建该文件会话

#### Scenario: 打开白名单之内的文件成功

- **WHEN** 白名单为临时目录 A，客户端请求打开 A 内的日志文件
- **THEN** 响应状态码为 200 且成功创建会话

#### Scenario: 符号链接指向白名单之外被拒绝

- **WHEN** 白名单为临时目录 A，A 内的符号链接指向 B 中的文件，客户端请求打开该符号链接
- **THEN** 响应状态码为 403

#### Scenario: 目录列表与导出路径越界被拒绝

- **WHEN** 白名单生效，客户端请求列出白名单外目录或导出到白名单外输出路径
- **THEN** 响应状态码为 403

#### Scenario: 未配置白名单保持兼容

- **WHEN** 访问策略未配置允许根目录，客户端打开任意存在的临时日志文件
- **THEN** 请求成功而不会因路径限制返回 403

### Requirement: 只读模式拒绝显式写入类 API

当启用只读模式时，导出到文件、工作区状态写入、工作区文件历史写入/删除、旧工作区配置保存、书签切换/清空/注释更新、缓存配置更新与清理 MUST 返回 403 且不产生持久化副作用；读取与计算类端点 MUST 保持可用。

#### Scenario: 只读模式拒绝导出到文件

- **WHEN** 启用只读模式，客户端请求 `POST /api/export_logs`
- **THEN** 响应状态码为 403 且输出路径不生成文件

#### Scenario: 只读模式拒绝工作区状态写入

- **WHEN** 启用只读模式，客户端请求 `PUT /api/workspace/state` 或 `POST /api/workspace/files/remove`
- **THEN** 响应状态码为 403

#### Scenario: 只读模式仍允许读取与计算请求

- **WHEN** 启用只读模式，客户端请求 `GET /api/version` 或 `POST /api/sync_all`
- **THEN** 请求不会被只读检查以 403 拒绝

#### Scenario: 只读模式拒绝书签写入

- **WHEN** 启用只读模式，客户端请求 `POST /api/toggle_bookmark`
- **THEN** 响应状态码为 403 且书签数据未改变

### Requirement: 前端从 URL 读取并统一注入访问凭据

前端启动时 MUST 从地址栏 `token` 查询参数读取令牌，保存到当前标签页的 sessionStorage 并立即从地址栏移除该参数；后续所有 REST 请求 MUST 自动附带 `Authorization: Bearer <token>`，WebSocket MUST 携带 `?token=`；URL 与 sessionStorage 均无令牌时 MUST 不附加任何鉴权信息。令牌不得写入 localStorage 或日志。

#### Scenario: 从查询参数提取令牌并清理地址栏

- **WHEN** 页面以 `/?token=abc123` 加载并调用鉴权工具获取令牌
- **THEN** 返回 `abc123`，地址栏不再包含 `token` 参数，sessionStorage 保存该令牌

#### Scenario: 后续请求自动附带令牌

- **WHEN** 当前标签页已有令牌 `abc123`，前端调用统一的鉴权 fetch 包装请求 API
- **THEN** 发出的请求头包含 `Authorization: Bearer abc123`

#### Scenario: 无令牌时不附加鉴权头

- **WHEN** 地址栏与 sessionStorage 均无令牌，前端调用统一的鉴权 fetch 包装
- **THEN** 请求头不包含 Authorization，WebSocket URL 不包含 token 参数

#### Scenario: 重新加载后从 sessionStorage 恢复令牌

- **WHEN** sessionStorage 已有令牌 `abc123` 且地址栏无 token 参数
- **THEN** 鉴权工具返回 `abc123` 并继续为请求附带 Authorization

### Requirement: 只读模式门禁与执行路由分类分离

只读模式是否为显式写入命令 MUST 由独立门禁判定，不得复用「是否走无锁读路径/actor」的执行路由分类。只读模式 MUST 拒绝且仅拒绝会产生持久化或文件系统写入的命令：`export_logs`、`convert_invalid_log`、`cancel_invalid_log_conversion`、工作区状态/文件写与删除、保存工作区配置、书签切换/清空/注释更新、缓存配置更新/清理、并发配置更新。`get_snapshot`、`ready`、`open_file`/`close_file`/`cli_open_paths`、`open_workspace`、`set_file_encoding`、`apply_view`、`set_decorations`、`search`、`check_file_watch` 等读取/计算/会话内命令 MUST 保持可用。

#### Scenario: 只读模式仍可打开与检索日志

- **WHEN** 以只读模式连接 RPC，依次发送 `get_snapshot`、`open_file`、`search`、`apply_view`、`check_file_watch`
- **THEN** 这些命令成功执行并返回快照/文件信息/搜索结果
- **AND** 不因只读门禁返回 Unauthorized

#### Scenario: 只读模式拒绝导出到文件

- **WHEN** 只读模式下发送 `export_logs` 指向一个可写输出路径
- **THEN** 返回 `Unauthorized` 结构化错误
- **AND** 输出路径不生成文件

#### Scenario: 只读模式仍拒绝显式持久化写入

- **WHEN** 只读模式下发送书签写入、工作区状态写入、缓存清理、并发配置更新或非法日志转换命令
- **THEN** 均返回 `Unauthorized`
- **AND** 不产生持久化副作用

#### Scenario: 非只读模式不受影响

- **WHEN** 未启用只读模式
- **THEN** 显式写入命令按正常权限与路径白名单校验执行

### Requirement: 路径白名单校验与执行使用同一 `~` 展开结果

本地宿主对所有接受文件系统路径的 RPC 命令（打开文件、列出目录/日志、工作区搜索根目录、导出输出路径、非法日志检查/转换、工作区状态/文件/配置读写与 `Ready` CLI 路径）MUST 在访问校验与实际文件系统操作之间使用同一 `~` 展开结果，支持 `~`、`~/...` 与 `~\...`（`HOME` 优先、`USERPROFILE` 回退）；校验通过后不得再以未展开的字面量路径执行。返回结果中的路径（导出结果路径、工作区搜索根、`Ready` 项）MUST 报告展开后的路径；工作区文档（`.loglayer/workspace.json`）MUST 写入展开后的工作区根。

#### Scenario: 带 `~` 的打开/搜索/导出成功

- **WHEN** 允许根目录为当前 HOME 且请求 `OpenFile(path="~/logs/app.log")`、`SearchWorkspace(root="~/logs")`、`ExportLogs(output_path="~/exports/out.txt")`
- **THEN** 全部成功，文件从 HOME 下读取、搜索结果根报告展开路径、导出文件实际写入 HOME 下的 `exports/out.txt`

#### Scenario: 工作区命令使用展开目录

- **WHEN** 请求 `PutWorkspaceState(folder_path="~/logs", ...)` 后 `GetWorkspaceState(folder_path="~/logs", ...)`
- **THEN** `.loglayer/workspace.json` 写入 HOME 下的 `logs` 目录且能读回相同值

#### Scenario: CLI 位置参数带 `~`

- **WHEN** `CliOpenPaths(paths=["~/logs/app.log"])` 后执行 `Ready`
- **THEN** 结果项 `ok=true` 且 `path` 为展开后的绝对路径

#### Scenario: 越界路径仍被拒绝

- **WHEN** 允许根目录限制生效且 `~/../outside.log` 或白名单外绝对路径请求打开文件
- **THEN** 返回未授权且不产生文件系统副作用

### Requirement: CLI 位置参数与 Ready 必须执行允许根目录白名单校验

`CliOpenPaths` 提交的路径与启动时 CLI 位置参数 MUST 在打开文件或切换工作区前执行 `path_allowed` 真实路径校验（包含 `~` 展开与符号链接解析）；白名单外路径 MUST 被跳过并输出带 `[CLI]` 前缀的错误日志，不得创建文件会话、不得切换当前工作区。`Ready` 响应中每个越界路径 MUST 返回 `ok=false`，白名单内合法路径 MUST 保持原有打开/目录切换行为。

#### Scenario: 越界 CLI 文件与目录被跳过

- **WHEN** 白名单为目录 A，`CliOpenPaths` 同时提交 A 内 `app.log`、目录 B 内 `secret.log` 与目录 B 本身，随后 `Ready`
- **THEN** 仅 `app.log` 对应结果 `ok=true` 且出现在打开文件列表
- **AND** 越界文件与越界目录对应结果 `ok=false`
- **AND** 当前工作区保持为 A（不切换到 B）

#### Scenario: 启动位置参数越界打印错误并跳过

- **WHEN** 以 `--allowed-root A` 启动并附带白名单外路径 B/app.log
- **THEN** 启动校验输出 `[CLI] Path outside allowed roots: ...` 且该路径不进入待打开队列
- **AND** 白名单内合法文件仍按原有流程校验/打开

### Requirement: 访问 URL 令牌查询值百分号编码

启动/提示输出的带令牌访问 URL MUST 对 `token` 查询值进行 URL 百分号编码（保留 RFC 3986 unreserved 字符 `A-Za-z0-9-._~`，其余字节编码为 `%XX`）；普通字母数字令牌的输出 MUST 保持不变；已有查询参数时 MUST 使用 `&token=` 追加。浏览器按查询参数解码后 MUST 能还原原始令牌用于 `/rpc?token=` 鉴权。

#### Scenario: 特殊字符令牌生成可解析 URL

- **WHEN** 显式令牌为 `a b&c=d#e+f/g?h%i中`
- **THEN** 访问 URL 为 `http://127.0.0.1:12345?token=a%20b%26c%3Dd%23e%2Bf%2Fg%3Fh%25i%E4%B8%AD`
- **AND** 查询参数解码结果为原始令牌

#### Scenario: 普通令牌与已有查询

- **WHEN** 令牌为 `abc` 或无令牌
- **THEN** 输出分别保持 `...?token=abc` 与原始 URL 不变
- **WHEN** URL 已包含 `?x=1`
- **THEN** 追加为 `?x=1&token=...`

### Requirement: CLI 临时端口使用实际绑定端口输出访问地址

当以 `--port 0` 启动本地宿主时，绑定成功后 MUST 读取监听套接字的实际端口，并将其用于启动日志 URL、显式/自动令牌的访问 URL 以及浏览器打开地址；不得输出或打开端口 `0` 的地址。非 0 端口行为保持不变。

#### Scenario: 临时端口启动日志

- **WHEN** 以 `--no-browser --port 0` 启动 `loglayer`
- **THEN** stderr 的监听日志打印 `http://<host>:<actual_port>` 且 `<actual_port>` 大于 0
- **AND** 服务监听在同一个实际端口上

### Requirement: 访问 URL 令牌查询参数位于 fragment 之前

拼接带令牌的访问 URL 时，token MUST 作为查询参数插入到 `#fragment` 之前（已有查询参数用 `&` 连接，无查询参数用 `?` 连接），并对令牌值做百分号编码；不得把 token 追加到 fragment 之后导致浏览器请求不携带凭据。

#### Scenario: 已有查询参数与 fragment

- **WHEN** 调用 `url_with_token("http://localhost:3000/?foo=1#frag", "abc")`
- **THEN** 结果为 `http://localhost:3000/?foo=1&token=abc#frag`

#### Scenario: 仅 fragment

- **WHEN** 调用 `url_with_token("http://localhost:3000/#frag", "abc")`
- **THEN** 结果为 `http://localhost:3000/?token=abc#frag`

### Requirement: IPv6 主机监听与访问地址使用方括号字面量

CLI `--host` 为 IPv6 地址（如 `::1` 或 `::`）时，宿主 MUST 在绑定地址与启动日志/带令牌访问 URL/浏览器打开地址中使用方括号形式（如 `[::1]:port`），不得输出 `http://::1:port` 这类非法 URL；未指定 IPv6 地址 `::` 的访问地址 MUST 映射到回环 `[::1]`，`0.0.0.0` 保持映射 `127.0.0.1`。已带方括号的 `[::1]` 输入 MUST 保持兼容。

#### Scenario: IPv6 回环主机

- **WHEN** 以 `--host ::1 --port 0 --no-browser` 启动
- **THEN** 监听日志输出 `http://[::1]:<实际端口>` 且端口大于 0

#### Scenario: IPv6 地址格式化

- **WHEN** 主机为 `::1`、`[::1]`、`::` 或 `[::]`
- **THEN** 绑定/URL 格式分别为 `[::1]`、`[::1]`、`[::1]`（`::` 的访问地址映射回环）

### Requirement: 前端 WebSocket 访问 URL 令牌位于 fragment 之前

`authWebSocketUrl` 在存在访问令牌时 MUST 将编码后的 `token` 查询参数插入到 `#fragment` 之前（已有查询参数用 `&` 连接，无查询参数用 `?` 连接），再拼回 fragment；不得将 token 追加到 fragment 之后导致浏览器不发送凭据。无令牌/无 fragment 行为保持不变。

#### Scenario: 查询参数与 fragment 共存

- **WHEN** 令牌为 `abc123` 且 `authWebSocketUrl('ws://127.0.0.1:12345/rpc?x=1#frag')` 被调用
- **THEN** 返回 `ws://127.0.0.1:12345/rpc?x=1&token=abc123#frag`

#### Scenario: 仅 fragment

- **WHEN** `authWebSocketUrl('ws://127.0.0.1:12345/rpc#frag')` 被调用
- **THEN** 返回 `ws://127.0.0.1:12345/rpc?token=abc123#frag`

### Requirement: 访问令牌解析裁剪空白且 CLI 优先于环境变量

访问令牌解析 MUST 复现旧 Python `AccessPolicy.resolve` 语义：显式提供的 CLI 令牌（即使为空串或纯空白）MUST 优先于 `LOGLAYER_TOKEN` 环境变量，不得在 CLI 为空/纯空白时回退读取环境变量；选定的令牌值 MUST 裁剪前后空白，裁剪后为空 MUST 视为未配置（回环主机保持无鉴权，非回环主机触发自动生成随机令牌）；未提供 CLI 令牌时读取并同样裁剪 `LOGLAYER_TOKEN`，裁剪后为空视为未配置。鉴权比较 MUST 使用裁剪后的令牌值。

#### Scenario: CLI 与 env 令牌裁剪空白

- **WHEN** 以 `--token "  secret-token  "` 解析回环主机访问策略
- **THEN** 策略令牌为 `secret-token`，`Bearer secret-token` 通过鉴权，带空白值不匹配

#### Scenario: 显式空 CLI 令牌覆盖环境变量

- **WHEN** CLI 提供空串或纯空白令牌，同时 `LOGLAYER_TOKEN` 环境变量为非空令牌
- **THEN** 解析结果令牌为未配置（`None`），不得回退使用环境变量值

#### Scenario: 未提供 CLI 令牌时使用 env 并裁剪

- **WHEN** CLI 未提供令牌，`LOGLAYER_TOKEN` 为 `"  env-token  "`
- **THEN** 策略令牌为 `env-token`

#### Scenario: 空白结果按未配置处理

- **WHEN** 选定令牌裁剪后为空（例如 `LOGLAYER_TOKEN="   "`）
- **THEN** 解析结果视为未配置；非回环主机自动生成令牌，回环主机不启用鉴权

### Requirement: 受管目录与回退临时目录安全创建

受管缓存与回退临时目录（工作区 `.loglayer` 及其 `decompressed`/`converted` 子目录、系统临时目录下按用户隔离的回退目录）创建/校验时 MUST 逐级拒绝符号链接与普通文件占位，MUST NOT 跟随符号链接在目标位置创建目录或写入文件；Unix 上目录 MUST 收紧为仅当前用户可访问（`0700`），验证真实可写后才能使用；用户作用域目录片段 MUST 净化为单级安全组件，不得由环境变量注入路径分隔符或 `..` 造成穿越。

#### Scenario: 回退临时目录为符号链接被拒绝

- **WHEN** 系统临时目录下用户作用域路径被预置为指向外部目录的符号链接，转换或 gzip 回退需要创建受管回退目录
- **THEN** 受管目录创建返回错误，不得在符号链接目标内创建 `converted`/`decompressed` 或写入缓存文件
- **AND** 符号链接本身保持不变

#### Scenario: 新建与遗留受管目录权限收紧

- **WHEN** 首次创建受管缓存目录，或复用旧版本遗留的同属主 `0755` 受管目录
- **THEN** 目录权限为仅当前用户可访问（无组/其他用户权限位）
- **AND** 目录通过可写探测后可正常读写

#### Scenario: 用户作用域净化

- **WHEN** `UID`/`USER`/`USERNAME` 等环境值为 `../../evil` 或包含路径分隔符
- **THEN** 生成的目录片段仅含单级安全字符，不含 `/`、`\` 或 `..` 路径组件
- **AND** 不产生越过系统临时目录的路径

### Requirement: 白名单路径判定必须解析悬空与最终分量符号链接

允许根目录白名单的路径判定 MUST 逐分量解析符号链接（包括目标尚不存在的悬空符号链接、最终分量符号链接与后缀中的目录符号链接），并对已存在的最长前缀按真实路径归一；解析结果位于白名单外或存在符号链接环时 MUST 按越界拒绝（fail-closed）。指向白名单内目标（即使目标尚不存在）的符号链接 MUST 保持允许。所有复用白名单判定的 RPC 与 CLI 入口（打开、目录列表、工作区搜索根目录、导出输出路径、工作区配置/状态/文件历史路径）MUST 统一生效。

#### Scenario: 悬空文件符号链接指向白名单外被拒绝

- **WHEN** 白名单为临时目录 A，A 内符号链接 `escape.txt` 指向白名单外尚不存在的文件 `B/leaked.txt`，客户端请求导出到 `A/escape.txt`
- **THEN** 路径判定返回越界（403），导出不成功
- **AND** 白名单外目标文件不得被创建

#### Scenario: 悬空目录符号链接与链接环被拒绝

- **WHEN** 白名单为 A，A 内目录符号链接 `escape-dir` 指向白名单外尚不存在的目录，或存在互相指向的符号链接环
- **THEN** 其下路径或链接自身均按越界拒绝

#### Scenario: 白名单内悬空符号链接保持允许

- **WHEN** 白名单为 A，A 内符号链接指向 A 内尚不存在的文件
- **THEN** 路径判定仍为允许

### Requirement: CLI 选项解析兼容等号语法并严格拒绝非法参数

本地宿主 CLI MUST 同时支持 `--option value` 与 `--option=value` 两种写法（`--port`、`--host`、`--token`、可重复 `--allowed-root`），两种写法必须产生相同配置并令令牌、只读模式与允许根目录白名单生效。布尔开关（`--no-browser`、`--read-only`）与 `--version`/`--help` MUST 拒绝内联值。未知选项、缺值（包括值选项后紧跟另一 `--*` 选项或 `--`）、非法 `--port`（非数字或超出 `u16` 范围）MUST 向 stderr 输出带 `[CLI]` 前缀的错误与用法并以退出码 2 立即退出，不得启动服务、不得静默忽略安全相关配置。`--` MUST 终止选项解析，其后所有参数（包括以 `--` 开头的名称）均按位置路径处理。`--token=` 显式空值 MUST 保留为显式 CLI 令牌（覆盖 `LOGLAYER_TOKEN` 后裁剪为空视为未配置）。

#### Scenario: 等号形式的安全选项生效

- **WHEN** 以 `--no-browser --port 0 --allowed-root=<根目录> --token=secret-token <根目录外路径>` 启动
- **THEN** 启动日志包含令牌访问 URL 与需要令牌提示
- **AND** 白名单外 CLI 路径输出 `[CLI] Path outside allowed roots: ...` 并被跳过

#### Scenario: 非法或未知选项快速失败

- **WHEN** 传入 `--port=not-a-number`、`--port 70000`、`--token`（缺值）、`--token --read-only`、`--allowed-root`（缺值）、`--read-only=true` 或未知 `--unknown-flag`
- **THEN** 进程不启动服务，stderr 输出 `[CLI]` 错误与用法，退出码为 2

#### Scenario: 选项终止符后按路径处理

- **WHEN** 以 `--` 传入以 `--` 开头的日志文件名
- **THEN** 该名称被当作位置路径而非未知选项

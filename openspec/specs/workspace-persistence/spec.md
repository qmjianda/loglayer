# workspace-persistence Specification

## Purpose
统一的工作区持久化底座。所有工作区级状态（布局、图层、书签、文件历史、设置）经统一接口持久化到 `.loglayer/` 下的 SQLite 存储，带 schema 版本，保证跨刷新/跨会话一致恢复。旧 `.loglayer/config.json` 与 `.loglayer/cache.db` 废弃删除，无数据迁移。

## Requirements

### Requirement: 统一持久化存储

系统 SHALL 提供单一的工作区持久化存储，承载布局、图层、书签、设置与文件历史，存储位置位于工作区 `.loglayer/` 目录内。

#### Scenario: 状态跨会话恢复
- **WHEN** 用户打开一个工作区
- **THEN** 该工作区的布局、图层、书签与文件历史从统一存储恢复
- **AND** 恢复后的状态与上次关闭时一致

### Requirement: schema 版本

系统 SHALL 为持久化数据维护 schema 版本，并为未来升级预留迁移框架。

#### Scenario: 版本记录
- **WHEN** 工作区存储被创建或打开
- **THEN** 存储带当前 schema 版本号
- **AND** 未来升级时可基于版本号执行迁移

### Requirement: 原子写入

系统 SHALL 以事务方式写入持久化数据，保证写入要么全部生效要么全部不生效。

#### Scenario: 布局写入
- **WHEN** 用户改变布局（拖拽/分屏/关闭面板）
- **THEN** 布局经原子事务写入存储
- **AND** 中途失败不产生半写状态

### Requirement: 布局标识与文件解耦

系统 SHALL 使用基于文件路径（uri）的稳定标识标识面板，而非每次会话变化的 fileId。

#### Scenario: 刷新后布局一致
- **WHEN** 用户打开若干文件（叠放或分屏）后刷新页面并重新打开工作区
- **THEN** 布局（分屏结构、叠放顺序、面板位置）与刷新前一致
- **AND** 不因 fileId 变化产生错误的分屏

### Requirement: 废弃旧存储文件

系统 SHALL 废弃并删除旧 `.loglayer/config.json` 与 `.loglayer/cache.db`，不进行数据迁移。

#### Scenario: 旧存储文件清理
- **WHEN** 应用检测到工作区存在旧 `config.json` 或 `cache.db`
- **THEN** 这些旧文件被移除
- **AND** 所有状态由新统一存储接管，无旧数据保留

### Requirement: 后端状态 API

系统 SHALL 提供后端 API 读写统一存储，前端经该 API 访问持久化状态。

#### Scenario: 前端读写状态
- **WHEN** 前端需要读取或写入布局/设置/书签
- **THEN** 经后端状态 API 完成读写
- **AND** 写入为原子事务

### Requirement: 恢复过程的可见状态

系统 SHALL 在用户打开工作区时恢复该工作区的布局、图层、书签与文件历史，并在恢复持久化状态尚未完成时展示明确的恢复中状态，而不是将其表现为普通空工作区。

#### Scenario: 有保存会话时显示恢复状态

- **WHEN** 用户打开一个包含上次会话文件的工作区，且持久化状态尚未返回
- **THEN** 编辑区展示工作区正在恢复的可见状态
- **AND** 不展示表示“没有打开文件”的普通欢迎空状态

#### Scenario: 文件列表返回后先建立文件面板

- **WHEN** 工作区持久化状态已返回且包含上次打开的文件，但文件索引仍在进行
- **THEN** 上次打开的文件面板立即出现在编辑区
- **AND** 每个文件面板继续展示其现有的加载或索引进度反馈

#### Scenario: 恢复完成后显示日志内容

- **WHEN** 已恢复文件的索引完成
- **THEN** 对应面板展示日志内容
- **AND** 工作区恢复状态不再阻挡编辑区交互

#### Scenario: 无保存会话时显示空工作区

- **WHEN** 用户打开一个没有可恢复文件的工作区
- **THEN** 编辑区展示普通空工作区欢迎状态
- **AND** 不展示工作区恢复中的状态

#### Scenario: 恢复文件不存在时降级为历史文件

- **WHEN** 保存会话中的文件路径已不存在或打开失败
- **THEN** 该文件不保持永久加载状态
- **AND** 其余可恢复文件仍可正常展示和打开

### Requirement: 恢复数据边界容错

系统 SHALL 在工作区会话恢复时校验持久化文件与图层结构：`files` 必须为数组；非法文件条目被跳过；`layers` 非数组视为空；单个图层缺少 `id`/`name`/`type` 时被丢弃，其余图层补齐 `enabled`、`config`、`isCollapsed` 默认值。单条坏数据不得导致整个工作区恢复失败或已打开会话清空。

#### Scenario: 非数组 files 不导致崩溃

- **WHEN** 持久化会话中的 `files` 不是数组
- **THEN** 恢复流程按空会话处理
- **AND** 应用进入空工作区状态，不抛出未捕获异常

#### Scenario: 单个坏图层不影响其他图层

- **WHEN** 某个文件的图层列表包含 `null` 或缺少 `type` 的图层
- **THEN** 仅该非法图层被丢弃
- **AND** 文件与其他合法图层正常恢复

#### Scenario: 恢复图层补齐 config

- **WHEN** 持久化图层缺少 `config` 字段
- **THEN** 恢复后该图层的 `config` 为 `{}`
- **AND** 选中该图层时配置表单正常渲染，不崩溃

### Requirement: 恢复失败可见提示

工作区恢复过程中若某个已打开文件因路径不存在或打开失败无法恢复，系统 SHALL 在降级为历史文件、结束 loading 状态的同时显示可见错误提示；每个失败文件最多提示一次。

#### Scenario: 恢复文件不存在时显示提示

- **WHEN** 工作区恢复调用 `openFile` 返回失败
- **THEN** 该文件不再保持加载状态
- **AND** 文件被降级为历史条目
- **AND** 界面显示包含文件名与“路径不存在或已变更”语义的错误 toast

#### Scenario: 多个文件失败时逐个提示

- **WHEN** 同一次工作区恢复中有多个文件打开失败
- **THEN** 每个失败文件各显示一次错误提示
- **AND** 其余成功文件继续正常恢复

### Requirement: 切换工作区重置会话保存哈希

工作区切换时，会话保存去重基线（`lastSavedHashRef`）SHALL 立即重置；恢复新工作区配置成功后再记录新工作区哈希。MUST NOT 沿用上一工作区的哈希抑制新工作区保存，即使两个工作区打开的会话内容哈希相同（如父子工作区共享同一文件路径）。

#### Scenario: 跨工作区相同内容仍保存

- **WHEN** 工作区 A 恢复会话（文件路径与 activeFilePath 为 H），切换到空工作区 B 后用户打开同一文件使会话哈希仍为 H，并调用 `saveConfig()`
- **THEN** 必须调用 `saveWorkspaceConfig(B 的配置路径, 配置)`
- **AND** 不因沿用 A 的已保存哈希跳过保存

#### Scenario: 恢复成功后不重复保存

- **WHEN** 切换到有保存会话的工作区 C 并成功恢复
- **THEN** 去重基线更新为 C 恢复后的哈希
- **AND** 内容未变化时后续自动保存不重复写盘

### Requirement: 工作区不可写时降级打开文件

当工作区 `.loglayer/` 目录无法创建或数据库无法初始化（目录只读、同名普通文件占用、权限或锁错误）时，`FileBridge` SHALL 降级为无元数据缓存、无工作区存储继续打开并索引日志文件，MUST NOT 因持久化初始化失败让 `open_file` 返回失败或让界面显示空内容；损坏数据库的隔离重建语义保持不变，不得把权限/锁错误误判为损坏。降级状态按工作区记忆，避免后续操作反复重试初始化失败；切换到可写工作区后 SHALL 恢复正常持久化。

#### Scenario: 只读工作区仍可打开并索引日志

- **WHEN** 日志目录内 `.loglayer` 无法创建（只读目录或同名普通文件占用），用户打开该目录内的日志文件
- **THEN** `open_file` 返回真且索引完成后发出包含完整行数的 `fileLoaded`
- **AND** 元数据缓存为空时跳过缓存读写，不抛出异常

#### Scenario: 降级期间工作区读写 API 安全返回默认值

- **WHEN** 工作区存储不可用，前端调用读取/写入工作区状态或文件历史
- **THEN** 读取返回空字符串或空列表，写入返回假
- **AND** 不向调用方抛出异常

#### Scenario: 同一不可用工作区不重复初始化

- **WHEN** 在降级工作区连续打开多个文件或查询缓存配置
- **THEN** 不重复尝试创建 `.loglayer` 数据库或存储
- **AND** 打开文件仍正常完成

#### Scenario: 切换到可写工作区恢复持久化

- **WHEN** 从不可写工作区切换到可写工作区
- **THEN** 元数据缓存与工作区存储重新初始化成功
- **AND** 工作区状态与文件历史读写恢复生效

#### Scenario: 权限或锁错误不被隔离

- **WHEN** 工作区数据库初始化遇到权限或数据库锁错误
- **THEN** 不重命名或隔离原数据库文件
- **AND** `WorkspaceStore` / `SqliteMetadataCache` 直接初始化仍抛出错误（保持既有契约）

### Requirement: 工作区读取接口无写盘与上下文副作用

`get_workspace_state`、`get_workspace_files`、`load_workspace_config` 等只读工作区接口对健康文档的读取 MUST 只读取/缓存内存文档，不得创建 `.loglayer` 目录或 `workspace.json`、不得重写已有健康文档、不得轮换/生成备份文件；带 `folder_path` 读取 MUST NOT 修改全局当前工作区上下文。缺失工作区/缺失文档返回安全默认值；损坏/旧/未来 schema 文档的隔离、备份恢复与清洗写回 MUST 保持既有恢复语义；写接口（`put_workspace_state`/`put_workspace_files`/`remove_workspace_file`/`save_workspace_config`）保持原有持久化与备份轮换行为。

#### Scenario: 读取缺失工作区不落盘

- **WHEN** 对尚未创建 `.loglayer` 的工作区目录调用 `get_workspace_state("missing", Some(root))`
- **THEN** 返回空字符串
- **AND** 不创建 `.loglayer/workspace.json`，不改变当前 `workspace_dir`

#### Scenario: 读取已有文档不改写不生成备份

- **WHEN** 已通过写接口生成 `workspace.json`（尚无备份文件），随后调用 `get_workspace_state` / `get_workspace_files` / `load_workspace_config`
- **THEN** `workspace.json` 字节保持不变
- **AND** 不生成 `workspace.bak.json`

#### Scenario: 只读模式读取不产生持久化副作用

- **WHEN** 只读模式下调用上述读取接口
- **THEN** 不产生任何磁盘写入或文件重命名

### Requirement: 工作区写入失败回滚内存文档

当 `.loglayer/` 不可写或 `workspace.json` 原子写失败导致持久化返回失败时，`put_workspace_state`/`put_workspace_files`/`remove_workspace_file`/`save_workspace_config` MUST 返回失败且将缓存的 `WorkspaceDoc` 回滚到本次调用前状态；后续 `get_workspace_state`/`get_workspace_files`/`load_workspace_config` MUST 继续返回回滚后的旧值或默认值，不得暴露未落盘的修改。持久化成功时保持原有写入、备份轮换与并发串行化语义。

#### Scenario: 不可写工作区写入失败后读取保持默认

- **WHEN** `.loglayer` 被普通文件占用，先后调用 `put_workspace_state("layout","L")`、`put_workspace_files([a.log])`、`save_workspace_config({files:[a.log],activeFilePath:"a.log"})`
- **THEN** 三个写调用均返回失败
- **AND** `get_workspace_state("layout")` 为空、`get_workspace_files()` 为空、`load_workspace_config()` 为空字符串

### Requirement: 工作区根路径归一化保证等价路径共享持久化文档

宿主接收工作区 `folder_path` 或从打开文件推导工作区根时，MUST 先归一为绝对词法路径（相对路径基于当前目录、消除 `.` 与 `..`，不解析符号链接）：`workspace_root_for_read`、`workspace_root_for`、`set_workspace_dir` 与打开文件会话的 `target_workspace` 必须使用同一归一化结果。等价的路径写法（如 `/ws` 与 `/ws/sub/..`）MUST 映射到同一内存文档缓存键与磁盘 `.loglayer/workspace.json`，通过一个写法写入的 KV 状态 MUST 能被另一写法读取且后续写入不得互相覆盖丢失。

#### Scenario: 等价路径互读并共享缓存

- **WHEN** 先经 `/tmp/ws` 写入 `a=1`，再经 `/tmp/ws/sub/..` 写入 `b=2`
- **THEN** 经 `/tmp/ws` 读取 `b` 返回 `"2"`，经 `/tmp/ws/sub/..` 读取 `a` 返回 `"1"`

#### Scenario: 后续写入不丢失另一路径数据

- **WHEN** 上述写入后再经 `/tmp/ws` 写入 `c=3` 并重启状态实例
- **THEN** 重新读取 `b=2` 与 `c=3` 均存在

### Requirement: 工作区持久化目录不得越界读写

工作区持久化读写 `.loglayer/workspace.json` 及其备份/损坏隔离文件前 MUST 校验 `.loglayer` 为真实目录而非符号链接；为符号链接或普通文件占位时读取 MUST 返回安全默认值、写入 MUST 返回失败并保持既有内存文档回滚语义，不得读取或写入工作区外部路径。

#### Scenario: `.loglayer` 为符号链接时写入失败且外部无文件

- **WHEN** 工作区目录下 `.loglayer` 是指向外部目录的符号链接，调用 `put_workspace_state` 等写入接口
- **THEN** 写入返回失败
- **AND** 外部目标目录不产生 `workspace.json`/备份/临时文件
- **AND** 内存文档回滚，后续读取返回默认值

#### Scenario: `.loglayer` 为符号链接时读取不读取外部文档

- **WHEN** 工作区 `.loglayer` 为指向外部目录的符号链接且外部目录存在 `workspace.json`
- **THEN** `get_workspace_state`/`get_workspace_files`/`load_workspace_config` 不读取该外部文档，返回空安全默认值

### Requirement: 受管工作区文档叶节点不得跟随符号链接

工作区持久化读写 `.loglayer/workspace.json`、`workspace.bak.json`、损坏隔离文件及其临时文件时，MUST 拒绝跟随受管目录内预置的符号链接：读取与恢复仅接受真实普通文件（符号链接视为缺失，不读取也不复制其外部目标）；写入/隔离 MUST 使用唯一临时文件名并以 `create_new` 方式创建（不得使用可预测固定临时名跟随预置链接），目标为符号链接时仅移除链接本身后原子替换，不得改写链接指向的外部文件。

#### Scenario: 预置临时文件符号链接不覆盖外部文件

- **WHEN** 工作区 `.loglayer/` 为真实目录且存在 `.loglayer/workspace.tmp -> /outside/victim.txt`，调用 `put_workspace_state` 写入状态
- **THEN** 外部 `victim.txt` 内容保持不变
- **AND** 工作区状态正常落盘并可在重启后读取

#### Scenario: 主文档或备份为符号链接

- **WHEN** `.loglayer/workspace.json` 或 `workspace.bak.json` 是指向外部合法工作区文档的符号链接
- **THEN** 读取接口返回空安全默认值，不暴露外部文档中的状态或文件历史
- **AND** 后续写入仅原子替换工作区内的链接本身，不修改外部文件，也不把外部内容轮换为备份

#### Scenario: 损坏隔离临时路径被预置链接

- **WHEN** 主文档截断损坏且 `.loglayer/workspace.corrupt.tmp` 为指向外部文件的符号链接
- **THEN** 损坏隔离原子写不跟随该链接，外部文件保持不变

### Requirement: 工作区文档内存缓存有界 LRU

宿主内存中的工作区文档缓存 MUST 有界：最多保留固定上限（32）个最近使用的工作区根，读入口与写入口共享同一 LRU 缓存；每次命中 MUST 刷新该根的最近使用顺序，超限时 MUST 淘汰最久未使用的根。被淘汰根后续访问 MUST 从磁盘 `.loglayer/workspace.json` 重新加载且持久化状态不丢失；工作区文档格式、写失败回滚与只读读取无落盘副作用语义保持不变。

#### Scenario: 写入超过上限时淘汰最久未使用根

- **WHEN** 宿主连续向 36 个不同工作区根写入状态（超过上限 32）
- **THEN** 内存缓存条目数始终不超过 32
- **AND** 最早写入且未被再次访问的工作区根从内存缓存淘汰，最新写入的根仍保留在缓存

#### Scenario: 读取刷新最近使用顺序

- **WHEN** 缓存已满且最旧根被再次读取访问，随后写入新的工作区根
- **THEN** 刚被访问的根保留在缓存
- **AND** 未访问的次旧根被淘汰

#### Scenario: 只读加载同样有界

- **WHEN** 只读接口连续读取超过上限数量的不同工作区根
- **THEN** 缓存条目数不超过上限，不因只读访问无限累积内存

#### Scenario: 被淘汰根重新加载且数据不丢失

- **WHEN** 已写入状态的工作区根被 LRU 淘汰后再次读取或切换新宿主实例读取
- **THEN** 从磁盘重新加载并返回淘汰前持久化的状态
- **AND** 缓存条目数仍不超过上限

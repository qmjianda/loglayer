# compressed-log-reading Specification

## Purpose
让 LogLayer 以只读方式打开 `.gz` 压缩日志并复用现有索引/搜索/图层分析链路，同时保持原始路径展示、书签持久化与对不支持的实时监视的明确降级。

## Requirements

### Requirement: 打开 .gz 日志必须解压到缓存并保持原始路径

当用户打开扩展名为 `.gz`（大小写不敏感）的文件时，系统 MUST 将 gzip 内容流式解压到缓存文件（优先工作区 `.loglayer/decompressed/`，不可写时回退系统临时目录），并以解压内容建立索引/会话；原始 `.gz` 文件 MUST NOT 被修改。会话展示的 `fileLoaded.path`、`file_info.path` 与 `fileLoaded.name` MUST 为原始 `.gz` 路径/名称，`size` 与 `lineCount` MUST 反映解压后的可读内容。

#### Scenario: 打开 gzip 日志并读取解压内容

- **WHEN** 工作区存在包含 4 行文本的 `app.log.gz`，通过 `open_file` 打开
- **THEN** 打开成功且 `fileLoaded` 报告 `path` 为原始 `.gz` 路径、`name` 为 `app.log.gz`、`lineCount` 为 4
- **AND** 会话读取路径指向工作区 `.loglayer/decompressed/` 下的解压缓存文件且内容与原始日志一致

#### Scenario: 解压缓存按源快照复用与失效

- **WHEN** 同一源 `.gz` 文件未变化时再次调用解压准备
- **THEN** 复用同一缓存文件而不重复解压
- **AND** 当源文件内容或 mtime 变化后再次准备时生成新的缓存文件，且旧缓存被清理

#### Scenario: 损坏的 gzip 文件打开失败但不留会话

- **WHEN** 打开一个扩展名为 `.gz` 但内容不是合法 gzip 的文件
- **THEN** `open_file` 返回 `false` 且该 `file_id` 未出现在会话列表中

### Requirement: 解压内容支持编码、JSON 元数据、搜索统计与书签持久化

对 `.gz` 会话，行读取、编码检测/手动编码切换、JSON Lines 字段采样、搜索与图层管线、级别统计、导出预览 MUST 基于解压内容产生与非压缩同内容文件等价的结果。书签与注释 MUST 以原始 `.gz` 路径为键持久化，关闭并重开后 MUST 恢复。

#### Scenario: GBK 编码的 gzip 日志正确解码

- **WHEN** 打开以 GBK 编码写入并 gzip 压缩的中文日志（显式 `encoding="gbk"`）
- **THEN** 会话编码为 `gbk` 且读取行内容为正确中文（无替换字符）

#### Scenario: gzip 内的 JSON Lines 被识别并采样字段

- **WHEN** 打开包含 JSON 对象行的 `.gz` 文件
- **THEN** `fileLoaded` 元数据中 `jsonLines` 为 `true` 且 `jsonFieldPaths` 包含字段路径

#### Scenario: 搜索与级别统计读取解压内容

- **WHEN** 对打开的 `.gz` 会话执行搜索与 `get_log_level_stats`
- **THEN** 搜索命中解压内容中的关键字且级别统计反映解压内容中的级别计数

#### Scenario: 书签以原始 .gz 路径持久化并跨重开恢复

- **WHEN** 在打开的 `.gz` 会话切换书签并写入注释，然后关闭并重新打开同一 `.gz`
- **THEN** 重新打开后书签与注释仍可读取

### Requirement: 压缩日志不提供实时监视且明确降级

对 `.gz` 会话调用 `check_file_watch` MUST 返回 `state` 为 `"unavailable"` 的状态且 MUST NOT 创建监视任务或把压缩字节作为追加日志解析；同一工作区中的普通未压缩文件实时监视为 MUST 保持原有行为。

#### Scenario: 压缩文件监视返回 unavailable

- **WHEN** 对打开的 `.gz` 会话调用 `check_file_watch`
- **THEN** 返回状态中 `state` 等于 `"unavailable"` 且会话 `watch_task` 为空

#### Scenario: 普通文件监视保持可用

- **WHEN** 对打开的普通 `.log` 会话调用 `check_file_watch`
- **THEN** 返回状态为 `ready` 或 `updating` 且监视流程正常推进

### Requirement: 工作区日志发现包含 .gz 文件

递归日志目录列表 `list_logs_in_folder` MUST 包含扩展名为 `.gz` 的普通文件（排除 `.loglayer` 内部目录）；前端文件夹上传过滤与文件选择 accept MUST 接受 `.gz` 文件。

#### Scenario: 目录递归列表收录 gzip 日志

- **WHEN** 目录中包含 `app.log.gz` 与 `plain.log`
- **THEN** 递归日志列表同时包含两者而排除 `.loglayer` 下缓存文件

#### Scenario: 前端文件夹上传接受 .gz 文件

- **WHEN** 用户通过文件夹上传选择包含 `app.log.gz` 的目录文件列表
- **THEN** `app.log.gz` 被纳入待打开文件（前端过滤接受 `.gz` 扩展名）

### Requirement: gzip 多成员流完整解压

`.gz` 日志解压 MUST 解码文件中的全部 gzip 成员（RFC 1952 允许成员顺序拼接），并按拼接顺序得到完整文本内容；任一成员损坏/Magic 非法 MUST 视为损坏 gzip 返回明确错误并清理临时与目标文件，不得留下部分解压内容。

#### Scenario: 多成员 gzip 完整解压

- **WHEN** 把分别压缩 `member1 line\n` 与 `member2 line\n` 的两个 gzip 成员拼接为一个 `.gz` 日志
- **THEN** 解压缓存文件内容恰为 `member1 line\nmember2 line\n`
- **AND** 会话索引/读取到两行完整内容

#### Scenario: 损坏 gzip 仍失败清理

- **WHEN** 打开非 gzip 字节或成员损坏的 `.gz` 文件
- **THEN** 返回明确错误且不残留目标/临时解压文件

### Requirement: 合法 gzip 打开失败同样清理派生解压缓存

对 `.gz` 文件的打开流程 MUST 在解压成功后任何失败路径（严格内容校验失败、请求编码不支持、编码校验取消/IO 错误、源索引打开失败）清理本次/该源快照的派生解压文件，并在目录为空时移除 `.loglayer/decompressed`；原始 `.gz` 文件 MUST NOT 被删除或修改。失败后文件不得出现在已打开文件会话中。

#### Scenario: gzip 内容是非法日志

- **WHEN** 打开内容为合法 gzip、但解压后含 NUL 字节（严格校验返回 invalid）的 `.log.gz`
- **THEN** 打开返回 `invalid_text_file` 错误
- **AND** `.loglayer/decompressed` 下不残留该快照的派生文件

#### Scenario: gzip 请求不支持的编码

- **WHEN** 打开内容合法的 `.gz` 文件并指定未知编码
- **THEN** 打开返回输入错误且 `decompressed` 目录不残留派生文件
- **AND** 原始 `.gz` 文件保持不变

### Requirement: 失败打开不遗留新建的空 `.loglayer` 目录

打开 `.gz` 文件失败（非 gzip/损坏成员、严格校验失败、未知编码或源索引失败）MUST 清理本次新建的派生缓存与 `.loglayer/decompressed`，且当工作区 `.loglayer` 目录为本次打开新建时 MUST 一并移除空目录；若 `.loglayer` 在打开前已存在（即使为空）或包含其他文件 MUST 保留。成功打开时的解压缓存复用/清理语义保持不变。

#### Scenario: 损坏 gzip 不创建工作区目录

- **WHEN** 在无 `.loglayer` 的目录内打开一个非法 gzip 文件
- **THEN** 打开失败且不打开文件会话
- **AND** 该目录下不存在 `.loglayer` 目录（无残留 `decompressed`/临时文件）

#### Scenario: 合法 gzip 校验或编码失败不创建空目录

- **WHEN** 打开合法 gzip 但内容校验失败或指定未知编码
- **THEN** 打开失败且 `.loglayer/decompressed` 无残留文件
- **AND** 若 `.loglayer` 原本不存在则同样不残留空的 `.loglayer` 目录

#### Scenario: 已存在的 .loglayer 目录保留

- **WHEN** 工作区在打开失败前已存在 `.loglayer`（含工作区文档）
- **THEN** 失败清理只删除本次派生缓存，不删除已有 `.loglayer` 或其中文件

### Requirement: gzip 解压区分损坏数据与输出写入失败

gzip 解压到受管缓存时 MUST 区分解码读取失败与目标文件写入失败：解码器读取/解压失败（损坏、截断或非法成员）MUST 返回 `InvalidData` 且不回退；输出文件 `write`/`flush` 失败（如工作区磁盘满 `ENOSPC`、配额或其它 I/O 错误）MUST 保留 `Io` 错误分类，使 `materialize_gzip` 能按工作区不可写策略回退到系统临时目录解压。

#### Scenario: 输出写入失败触发临时目录回退分类

- **WHEN** 解码合法 gzip 时目标 writer 返回写入 I/O 错误
- **THEN** 复制函数返回 `CoreError::Io` 而非 `InvalidData("invalid gzip")`

#### Scenario: 损坏 gzip 仍为无效数据

- **WHEN** 对非 gzip 字节流/损坏成员执行解压复制
- **THEN** 返回 `CoreError::InvalidData` 且不触发临时目录回退

### Requirement: gzip 解压缓存必须在源内容或文件身份变化时失效

准备 gzip 解压缓存时，缓存快照键 MUST 同时覆盖源文件内容采样指纹与文件元数据/身份（mtime、大小、Unix dev/ino/ctime、Windows creation_time），MUST NOT 仅以 mtime+size 判定缓存可复用。当源 `.gz` 内容被改写（包括同大小、同 mtime 的原地改写或恢复 mtime 的替换/同步）后再次准备或打开、工作区搜索该 `.gz` 文件时，MUST 生成新的解压缓存并返回/索引最新解压内容，同时清理旧的过期解压缓存；源内容与文件身份均未变化时 MUST 继续复用既有缓存文件。

#### Scenario: 同大小同 mtime 内容改写不复用旧缓存

- **WHEN** 打开 `.gz` 后源文件被替换为同压缩大小、不同文本内容的合法 gzip，并将 mtime 恢复为原值
- **THEN** 再次 `materialize_gzip` 返回新的解压缓存路径且内容为新文本
- **AND** 重新 `open_file` 读取内容为新文本

#### Scenario: 未变化源复用缓存

- **WHEN** 同一未变化的 `.gz` 文件连续两次调用 `materialize_gzip`
- **THEN** 两次返回同一解压缓存路径且读到的内容与原始日志一致
- **AND** 旧快照缓存被清理

### Requirement: gzip 解压受管目录不得跟随符号链接逃逸

`materialize_gzip` 在工作区缓存路径 `.loglayer/decompressed` 被符号链接或普通文件占用、或经共享防线判定不可用时 MUST 不跟随符号链接写入工作区外部，而回退到按用户隔离的安全临时目录（`<temp>/loglayer-<scope>/decompressed`）完成解压；回退目录经共享防线校验（非符号链接、私有权限、可写），校验失败 MUST 返回错误且不写入目标位置。

#### Scenario: 工作区 `.loglayer` 为符号链接时安全回退

- **WHEN** 工作区 `.loglayer` 是指向外部目录的符号链接并打开其中的 `.gz` 日志
- **THEN** 解压缓存写入安全临时回退目录而非符号链接目标
- **AND** 外部目标目录不产生任何解压文件
- **AND** 会话可正常读取解压内容

#### Scenario: 回退临时目录为符号链接被拒绝

- **WHEN** 系统临时目录下用户作用域路径被预置为指向外部目录的符号链接且工作区缓存不可用
- **THEN** `materialize_gzip` 返回错误且不向外部目录写入解压文件

### Requirement: gzip 解压缓存条目不得复用预置符号链接

gzip 解压缓存（工作区 `.loglayer/decompressed/` 与按用户隔离的回退目录）MUST 仅复用真实普通文件缓存条目；预置的符号链接、目录或其他非普通文件占位 MUST NOT 被当作有效缓存读取，MUST 仅移除该条目/链接本身（绝不跟随链接目标、不改写外部文件），随后重新解压源 `.gz` 到新的普通文件。

#### Scenario: 预置缓存条目为外部文件符号链接

- **WHEN** 工作区 `.loglayer/decompressed/<source_id>-<snapshot>.log` 被预置为指向外部文本文件的符号链接，随后打开对应 `.gz` 日志
- **THEN** 宿主不读取该外部文件作为日志内容
- **AND** 缓存条目被重新生成的普通解压文件替换，日志内容与 gzip 原始内容一致
- **AND** 外部目标文件内容保持不变

#### Scenario: 正常缓存条目继续复用

- **WHEN** 缓存条目是此前成功解压生成的真实普通文件且源快照未变化
- **THEN** 继续直接复用该缓存条目，不重复解压

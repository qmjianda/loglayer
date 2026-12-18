# index-cache-consistency Specification

## Purpose

行偏移索引、过滤结果与搜索结果缓存均绑定计算时文件快照的大小与哈希；内存与 SQLite 命中都校验当前文件，追加、同大小改写或快照后变化都会失效并重算，后台缓存写入不再把旧偏移打上新文件哈希。

## Requirements

### Requirement: 索引缓存必须绑定索引快照

行偏移索引缓存条目 SHALL 使用**本次索引读取的快照**（文件大小 + 前/后 8KB 哈希）标识，不得使用后台写缓存时的最新文件状态。写缓存前若当前文件与快照不一致，MUST 跳过写入。内存与 SQLite 缓存命中时 MUST 同时校验文件大小与哈希；任一不一致 MUST 视为未命中并重新索引。

#### Scenario: 后台写缓存延迟到追加之后

- **WHEN** 1 行文件索引完成后，后台缓存线程尚未执行，文件被追加为 2 行，随后线程执行
- **THEN** 关闭并重开文件必须重新索引，得到 2 行，不得命中 1 行旧缓存

#### Scenario: 内存缓存同大小改写

- **WHEN** 文件 `aaa\n` 已索引并写入内存缓存，随后被改写为同大小 `a\nb\n`
- **THEN** 重开文件必须重新索引，得到 2 行

#### Scenario: SQLite 缓存同大小改写

- **WHEN** SQLite 中存有旧文件快照的索引，文件被同大小内容改写
- **THEN** `get` / `get_offsets` 返回未命中并使旧条目失效

#### Scenario: 未变更文件命中

- **WHEN** 文件内容与索引快照一致
- **THEN** 重开文件命中缓存（`from_cache=True`）且行数正确

### Requirement: 派生结果缓存绑定计算时的快照

过滤结果缓存与搜索结果缓存 SHALL 记录管线开始时的文件快照哈希，不得在管线结束写缓存时重新计算当前文件哈希。读取缓存时 MUST 用当前文件哈希校验；不一致 MUST 视为未命中。

#### Scenario: 管线期间文件追加

- **WHEN** 管线基于 1 行快照计算后文件被追加为 2 行，随后写入过滤/搜索缓存
- **THEN** 下次读取这两个缓存必须未命中并重新计算

#### Scenario: 文件未变化

- **WHEN** 文件在管线计算和缓存写入期间未变化
- **THEN** 过滤/搜索缓存可正常命中

### Requirement: 后台缓存写回与工作区切换隔离

索引完成后异步写回 SQLite 缓存 MUST 绑定发起写回时的工作区 cache 实例；若写回执行前工作区已切换或原 cache 已关闭，MUST 丢弃该次写回而不是写入新工作区缓存或抛出错误。

#### Scenario: 切换工作区后延迟写回不污染新工作区

- **WHEN** 文件在 ws1 索引完成并排队后台写回，但写回执行前工作区切换到 ws2
- **THEN** 延迟写回被丢弃
- **AND** ws2 的缓存中不出现 ws1 文件条目
- **AND** 不输出写缓存异常日志

#### Scenario: 同一工作区延迟写回仍生效

- **WHEN** 文件索引完成并排队后台写回，执行时仍处于同一工作区
- **THEN** 缓存条目正常写入当前工作区 cache
- **AND** 同工作区重新打开文件可命中缓存

### Requirement: 索引完成信号期间关闭文件不影响快照写回

索引完成后进入收尾阶段时，系统 MUST 在发出 `fileLoaded` 信号之前捕获当前工作区 cache、行偏移与文件内容快照哈希；即使 `fileLoaded` 回调或并发 `close_file` 关闭会话，MUST 不再因 mmap/handle 已释放而跳过缓存写回或访问已关闭资源。

#### Scenario: fileLoaded 回调中立即关闭文件

- **WHEN** 文件索引完成，订阅者在 `fileLoaded` 回调内同步调用 `close_file`
- **THEN** 后台缓存写回仍使用已捕获快照 hash/size/cache 完成
- **AND** 对应工作区 cache 出现该文件索引条目
- **AND** 不输出写缓存错误或访问无效 mmap

### Requirement: open_file 缓存读取与工作区切换串行化

`FileBridge` 对工作区切换与缓存生命周期 SHALL 使用统一互斥锁：`set_workspace_dir`、`_ensure_cache` 与 `open_file` 中“初始化工作区 + 读取缓存偏移”段 MUST 串行执行。并发 `set_workspace_dir`（如自动保存/布局保存触发工作区写接口）MUST 等待进行中的 `open_file` 缓存查询结束，不得关闭正在使用的 SQLite 缓存连接或导致 `open_file` 返回 False；切换完成后后续操作使用新工作区缓存。

#### Scenario: open_file 查询缓存期间切换工作区

- **WHEN** 文件 A 正在 `open_file` 的 `get_offsets` 缓存查询阶段，另一线程调用 `set_workspace_dir(ws2)`
- **THEN** `set_workspace_dir` 等待查询完成后再关闭旧缓存并切换到 ws2
- **AND** `open_file` 返回 True 且建立会话，不出现 `NoneType`/已关闭连接异常
- **AND** 切换最终完成，`_workspace_dir` 指向 ws2

#### Scenario: 已有会话与缓存命中不受影响

- **WHEN** 顺序执行 `set_workspace_dir` 后打开文件并命中缓存
- **THEN** 仍从对应工作区缓存读取偏移并正确建立会话

### Requirement: 管线 CacheStore 访问与并发工作区切换串行化

`FileBridge` 获取 `CacheStore` 以及通过其查询/写回过滤与搜索缓存 MUST 在 `_workspace_lock` 内执行。`_start_pipeline` 的缓存 lookup、`_commit_pipeline_result` 的缓存写回、`get_diagnostics` 的缓存统计读取、`get_cache_config`/`set_cache_size_mb`/`clear_cache` 的缓存对象访问与并发 `set_workspace_dir` MUST 串行，不得因旧 SQLite 缓存连接被关闭而抛 `NoneType`/已关闭连接异常。

#### Scenario: 管线查询过滤缓存期间切换工作区

- **WHEN** 线程 A 正在 `_start_pipeline` 的 `cache_store.get_pipeline` 查询，线程 B 同时调用 `set_workspace_dir(ws2)`
- **THEN** 线程 B 等待缓存查询完成后才关闭旧 SQLite 缓存并切换到 ws2
- **AND** 线程 A 不抛 `NoneType`/已关闭连接异常，管线按 lookup 结果继续
- **AND** 切换完成后 `_workspace_dir` 指向 ws2

#### Scenario: 管线写回与配置清理并发切换

- **WHEN** 管线写回过滤/搜索缓存，或 `/api/cache_config`/`/api/cache/clear` 访问缓存时发生工作区切换
- **THEN** 操作使用同一工作区缓存实例完成或在锁内安全创建新实例，不抛已关闭数据库异常

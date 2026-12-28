# revisioned-workspace-state Specification

## Purpose
以单写者版本化状态、原子命令和类型化 RPC 统一管理工作区与文件会话，使迟到、乱序、并发或切换操作无法破坏当前状态。

## Requirements

### Requirement: 单一权威状态与命令原子提交

每个工作区 SHALL 只有一个权威状态所有者；所有状态变更以命令执行，先完成输入、文件、压缩包与配置校验并准备资源，再一次性原子提交。任何失败、取消或非法输入 MUST 不改变当前状态、不切换工作区、不写入持久化状态、不残留临时资源。

#### Scenario: 打开非法文件失败

- **WHEN** 用户尝试打开不存在路径、非法日志或损坏 gzip 文件
- **THEN** 命令返回明确错误
- **AND** 当前打开文件、活动标签、工作区路径与持久化状态保持不变
- **AND** 不残留解压缓存、临时文件或失败会话

#### Scenario: 非法同步配置不破坏现有视图

- **WHEN** 渲染层或过滤层同步请求包含非法结构或未知类型
- **THEN** 请求失败并报告错误
- **AND** 已有图层、搜索结果、选定行与可见内容保持提交前状态

#### Scenario: 成功命令原子生效

- **WHEN** 合法命令（打开、关闭、应用条件、切换编码等）提交
- **THEN** 观察者只看到提交前或提交后的完整状态，不看到中间态

### Requirement: 版本化快照与全局过期结果丢弃

所有状态、响应与事件 SHALL 携带单调 revision/sequence 与源版本标识；客户端 MUST 只应用当前活动上下文的响应与事件，来自旧文件、旧工作区、旧视图或乱序的迟到结果 MUST 被丢弃或取消。该规则 MUST 对所有操作统一生效，而不是由各面板自行维护请求序号。

#### Scenario: 快速连续导航乱序返回

- **WHEN** 用户连续触发多次文本搜索导航或书签导航，后端响应乱序返回
- **THEN** 仅最后一次请求对应的结果被应用
- **AND** 较早响应不得改变滚动位置、当前匹配或高亮

#### Scenario: 切换文件或面板后旧响应到达

- **WHEN** 请求发出后用户切换文件、标签或面板，随后旧请求响应才返回
- **THEN** 旧响应被判定为过期并丢弃
- **AND** 当前文件与面板状态不受影响

#### Scenario: 工作区切换后的迟到提交

- **WHEN** 文件索引或查询在工作区 A 执行期间用户切换到工作区 B，任务随后完成
- **THEN** 结果不得写入、显示或持久化到工作区 B

### Requirement: 连接恢复与快照重同步

RPC 连接断开并重连后，系统 SHALL 以权威快照加事件 sequence 恢复工作区、打开文件与当前视图状态，只补发缺失事件或重建视图；断线前迟到事件与重复事件 MUST NOT 重复应用。

#### Scenario: 重连后状态恢复

- **WHEN** 连接断开期间后端状态发生变化，随后连接重新建立
- **THEN** 客户端恢复为服务端当前工作区与文件视图状态
- **AND** 不丢失打开文件、条件、书签或布局

#### Scenario: 重复或过期事件

- **WHEN** 重连后事件流包含已应用 sequence 或旧 revision 的事件
- **THEN** 系统忽略该事件，不产生重复状态变更

### Requirement: 服务端权威工作区文档

工作区状态（打开文件、标签、布局、每文件视图/条件/显示规则、书签、设置）SHALL 由服务端单写者持久化；写入 MUST 保持原子性与 schema 版本，文档损坏时 MUST 隔离坏数据或回退备份而不清空整个工作区。前端 MUST NOT 维护第二份保存基线或使用内容哈希与后端竞争保存。

#### Scenario: 快速切换标签期间保存

- **WHEN** 用户快速切换标签、工作区或文件，多个保存触发并发出现
- **THEN** 服务端以一致顺序写入完整文档
- **AND** 不出现新工作区被旧哈希抑制保存或旧视图覆盖新视图

#### Scenario: 文档部分损坏

- **WHEN** 持久化文档包含非法条目或截断 JSON
- **THEN** 系统丢弃坏条目或回退备份
- **AND** 工作区恢复流程给出可见错误提示且不导致整页崩溃

#### Scenario: 恢复文件失败

- **WHEN** 恢复工作区时某个已打开文件不存在或无法打开
- **THEN** 该文件降级为历史记录并显示可见错误
- **AND** 其余文件与状态继续恢复

### Requirement: 单一类型化 RPC 与稳定错误分类

前后端通信 SHALL 使用单一类型化 RPC 协议承载命令、响应、事件、取消与订阅；类型由单一事实源生成且在 CI 校验无漂移。错误 MUST 携带稳定分类（如非法输入、未找到、不可用、取消、过期、冲突）与结构化上下文；业务载荷 MUST NOT 以二次编码的 JSON 字符串嵌套传输。

#### Scenario: 协议类型漂移检测

- **WHEN** 修改服务端协议类型但未重新生成客户端类型
- **THEN** 生成校验或构建检查失败并指出漂移位置

#### Scenario: 错误可分类处理

- **WHEN** 客户端收到打开失败、取消、过期或非法配置错误
- **THEN** 错误包含稳定分类码与请求/资源上下文
- **AND** 客户端按分类展示错误或静默丢弃过期结果

#### Scenario: 行窗口数据不双重转码

- **WHEN** 客户端请求可见行窗口
- **THEN** 载荷作为结构化字段一次序列化传输
- **AND** 服务端与客户端均不再对同一载荷执行二次 JSON 编解码

### Requirement: 并发文件生命周期安全

在关闭、重开、切换工作区、文件截断/替换或并发任务完成时，系统 SHALL 保证迟到结果不会提交到新会话；仍在执行的读写 MUST 使用有效资源或返回明确错误，不得因句柄或映射提前释放而崩溃、静默失败或跳过必要清理。

#### Scenario: 索引期间关闭文件

- **WHEN** 文件正在索引时用户关闭该文件
- **THEN** 索引任务被取消并释放资源
- **AND** 不抛出已关闭资源异常、不向已关闭会话提交结果

#### Scenario: 关闭后立即重开同一文件

- **WHEN** 用户关闭文件后立即重新打开同一路径
- **THEN** 新会话基于最新源版本工作
- **AND** 旧会话迟到结果不会污染新会话

### Requirement: 窗口与范围读取请求有界

RPC `read_visible_lines` 的单次行数 MUST 钳制在 2,000 行以内（负值按 0 处理，超大 `u64` 在任意平台不得因 `usize` 截断而改变上限）；RPC `get_search_matches_range` 的单次返回匹配数 MUST 钳制在 10,000 条以内，`start_rank` 超范围 MUST 以 O(1) 判定并返回空列表而不是 panic、回绕或线性遍历全部匹配；RPC `get_search_results_page` 对 `start_rank < 0` 或 `count <= 0` MUST 返回空页，`count` 上限 200；缓存配置 `set_cache_config` 的容量字节换算 MUST 使用饱和乘法，极大 `cacheSizeMb` 不得触发整数溢出 panic。正常可见窗口与分页请求语义保持不变。

#### Scenario: 超大可见行窗口被钳制

- **WHEN** 打开 12,000 行文件并发送 `read_visible_lines { startLine: 0, count: 1_000_000 }` 或 `count: u64::MAX`
- **THEN** 响应行数不超过 2,000 行
- **AND** 正常 `count: 3` 请求仍返回完整 3 行

#### Scenario: 超大搜索匹配范围被钳制

- **WHEN** 文件有 12,000 行搜索匹配并发送 `get_search_matches_range { startRank: 0, count: 1_000_000 }`
- **THEN** 响应 `ranks` 长度为 10,000
- **AND** 首项仍为第 0 个匹配的物理行号

#### Scenario: 溢出起止安全处理

- **WHEN** 请求的 `start_rank` 超过可用匹配数或无法表示为 `usize`
- **THEN** 返回空列表而不是 panic 或回绕读取
- **AND** 该越界判定为 O(1)，不得线性遍历全部匹配
- **WHEN** 搜索匹配范围请求 `count` 为 0，或搜索分页请求 `count <= 0` / `start_rank < 0`
- **THEN** 分别返回空列表/空页而不是返回第一行或第一页
- **WHEN** 发送 `set_cache_config { cacheSizeMb: u64::MAX }`
- **THEN** 请求成功且容量按饱和值设置、不触发整数溢出 panic
- **AND** 宿主单写者 actor 继续响应后续 `ping` 等 RPC

### Requirement: 打开中的文件可被关闭或重开取消

当 `OpenFile` 任务尚在准备/索引（未提交会话）时，对同一 `file_id` 的 `CloseFile` MUST 被接受（`Ack.ok=true`），取消该打开任务的取消令牌，并保证任务完成后不提交会话、不发出 `FileLoaded` 事件，且从待打开记录中清理；对同一 `file_id` 的新 `OpenFile` MUST 取消旧任务，旧任务完成时不得覆盖新任务或污染会话，仅最新且仍有效的打开可提交。

#### Scenario: 索引期间关闭文件

- **WHEN** 对 50 万行日志发起 `OpenFile` 后立即对同一 `file_id` 发送 `CloseFile`
- **THEN** `CloseFile` 返回 `Ack { ok: true }`
- **AND** `OpenFile` 返回取消/错误结果且文件不出现在打开文件快照中

#### Scenario: 旧任务迟到提交被拒绝

- **WHEN** 已取消（关闭/被新打开取代/工作区切换）的旧打开任务完成并发送提交
- **THEN** actor 不创建或覆盖该文件会话并释放旧会话资源
- **AND** 待打开记录在成功、失败或取消后均被清理

### Requirement: 编码切换请求可取消且取消后不得提交

`SetFileEncoding` 任务 MUST 使用请求自身的取消令牌（而不是另建不可被 RPC 取消的令牌）；RPC `Cancel`、连接关闭或新请求取代时 MUST 取消该任务；任务完成前/actor 提交前若令牌已取消 MUST 返回 `Cancelled` 且保持会话编码、源版本、索引与渲染结果不变，不得发出 `FileLoaded` 或提交新编码。失败、取消或栅栏拒绝后 MUST 按当前 `job_seq` 释放 `active_cancel`，并恢复被抢占的监视 `updating` 状态；提交新源版本前 MUST 失效旧源在途监视任务。

#### Scenario: 取消进行中的编码切换

- **WHEN** 对已打开 UTF-8 文件发起 `set_file_encoding` 切换到 GBK，请求进入 dispatch 后发送 RPC `Cancel`
- **THEN** 请求返回 `Cancelled` 分类
- **AND** 会话编码保持 `utf-8`、未提交新源版本
- **AND** 会话 `active_cancel` 被清理，被抢占的 `updating` 监视状态恢复 `ready` 并广播事件

#### Scenario: 新编码请求取代旧请求

- **WHEN** 旧编码切换任务尚有在途计算时发起新的编码切换
- **THEN** 旧任务令牌被取消且其迟到 CommitEncoding 被拒绝，仅最新请求按栅栏提交

#### Scenario: 编码切换成功失效旧源监视并广播 ready

- **WHEN** 监视刷新处于 `updating` 时发起并成功完成编码切换
- **THEN** 在途旧监视任务令牌被取消并失效
- **AND** 会话发布 `FileWatchUpdated { state: ready }` 且 GET_FILE_INFO 显示 `ready`

### Requirement: 会话异步任务失败或取消按任务序号释放状态

计划/搜索/过滤任务与监视刷新在失败、取消、被取代或栅栏拒绝时，MUST 仅在任务序号仍等于当前会话序号时清理 `active_cancel`/`watch_cancel`，不得误清后续新任务令牌；仍属当前任务的监视刷新失败或被栅栏拒绝时 MUST 恢复 `ready`、递增 `revision/sequence` 并广播 `FileWatchUpdated`，不得覆盖新任务状态。

#### Scenario: 编码或计划任务失败清理令牌

- **WHEN** `set_file_encoding` 因未知编码失败，或 `search` 因非法正则失败
- **THEN** 请求返回错误分类
- **AND** 会话不残留 `active_cancel` 令牌，被抢占的监视状态不停留在 `updating`

#### Scenario: 监视刷新被视图栅栏拒绝恢复 ready

- **WHEN** 监视刷新在途期间 `ApplyView` 推进 `job_seq` 使 `CommitWatch` 栅栏拒绝
- **THEN** 会话恢复 `WatchState::Ready`、清理 `watch_cancel` 并广播 `FileWatchUpdated`
- **AND** 未提交的刷新结果不改写当前源内容

### Requirement: 热路径内容读取校验源基线并在刷新前拒绝混合视图

`read_visible_lines`、`read_display_rows`、`get_lines_by_indices`、`get_search_results_page`、`get_log_level_stats` 等读取会话源内容的热路径 MUST 在读取前校验会话记录的源基线（文件身份、大小、mtime、ctime）与磁盘当前文件一致。若文件已被外部替换、截断或原地改写（旧前缀与快照内容指纹不一致），宿主 MUST 返回可静默丢弃的 `stale` 错误而不得返回基于旧行索引切分新字节的混合/陈旧内容；待 `CheckFileWatch` 刷新提交新源版本后，同一读取 MUST 恢复并返回新版本内容。仅当磁盘文件在同一身份上纯追加且旧前缀指纹未改写时，MAY 继续返回旧快照（新文件的一致前缀）。元数据未变化时基线校验仅允许 O(1) 元数据检查，不得每次读取采样全文或 512KiB 内容指纹。

#### Scenario: 同大小原地改写后刷新前拒绝热读

- **WHEN** 已打开日志文件在同 inode 上被外部改写为同大小不同内容，尚未触发 `CheckFileWatch` 刷新
- **THEN** `read_visible_lines`、`read_display_rows`、`get_lines_by_indices`、`get_search_results_page`、`get_log_level_stats` 返回 `stale` 错误而不是混合/新字节内容
- **AND** `CheckFileWatch` 刷新提交后读取返回改写后的完整新内容

#### Scenario: 外部轮转替换后刷新前拒绝陈旧热读

- **WHEN** 已打开日志路径被外部替换为不同 inode 的新文件，且旧会话快照仍映射原 inode
- **THEN** `read_visible_lines` 与 `read_display_rows` 返回 `stale` 错误而不是旧文件内容
- **AND** 刷新提交后 `get_lines_by_indices` 返回新文件内容

#### Scenario: 安全追加在刷新前保留旧一致快照

- **WHEN** 已打开日志仅在同一 inode 尾部追加新行，旧前缀字节未改写，尚未触发监视刷新
- **THEN** 热路径读取继续返回刷新前的旧版本内容（不含未索引的新行）
- **AND** 监视刷新提交后返回包含新行的新版本

#### Scenario: 常驻热读性能预算

- **WHEN** 源文件元数据未变化时反复执行行窗口/搜索分页/显示行读取
- **THEN** 每次基线校验只比较元数据（O(1) `stat`），不读取或哈希文件内容
- **AND** 仅在元数据变化时对旧前缀执行一次有界采样校验并按该元数据缓存结果

### Requirement: 视图计划、装饰与书签操作校验源基线

`apply_view`/`search` 计划计算、`set_decorations` 渲染层变更、书签读取与写入（`get_bookmarks`、`get_nearest_bookmark_index`、`get_nearest_bookmark_physical`、`toggle_bookmark`、`update_bookmark_comment`）以及后台图层统计 MUST 与热路径读取共享同一源基线栅栏。若文件已被外部替换、截断或原地改写（旧前缀与快照内容指纹不一致），宿主 MUST 返回可静默丢弃的 `stale` 错误或放弃过期后台统计，不得基于旧行索引提交混合计划、返回错误锚点定位、写入/持久化错误书签或发布混合统计；仅当磁盘文件在同一身份上纯追加且旧前缀指纹未改写时 MAY 继续基于旧快照服务。待 `CheckFileWatch` 刷新提交新源版本后，上述入口 MUST 恢复并可正常提交新视图/书签。常驻基线校验仍只允许 O(1) 元数据检查。

#### Scenario: 同大小原地改写后拒绝视图/搜索/装饰与书签操作

- **WHEN** 已打开日志文件在同 inode 上被外部改写为同大小不同内容，尚未触发 `CheckFileWatch` 刷新
- **THEN** `apply_view`、`search`、`set_decorations`、`get_bookmarks`、`get_nearest_bookmark_index`、`toggle_bookmark`、`update_bookmark_comment` 均返回 `stale` 错误
- **AND** 被拒绝的切换/评论不改变内存或持久化书签
- **AND** `CheckFileWatch` 刷新提交后视图、搜索与书签操作恢复可用并反映新内容

#### Scenario: 计划计算期间源变化丢弃提交

- **WHEN** `apply_view`/`search` 计划任务在后台计算期间磁盘源被替换或原地改写，随后 `CommitPlan` 到达
- **THEN** 宿主清理当前任务取消令牌并返回 `stale`
- **AND** 不提交混合计划、不写入计划缓存、不广播新的 `PipelineFinished`

#### Scenario: 安全追加仍服务旧快照

- **WHEN** 已打开日志仅在同一 inode 尾部追加新行，旧前缀字节未改写，尚未触发监视刷新
- **THEN** `apply_view`、`set_decorations` 与书签读取/写入仍可基于旧快照正常完成
- **AND** 监视刷新提交后切换到包含新行的新版本

#### Scenario: 后台统计不发布陈旧混合结果

- **WHEN** 后台图层统计计算或发布前源基线变为陈旧
- **THEN** 宿主放弃该次统计并不发布 `statsFinished`
- **AND** 不影响其他会话/文件统计

### Requirement: 文件元数据快照校验源基线且陈旧时不跨版本解析书签锚点

`GetFileInfo` MUST 与热路径读取/视图/书签操作共享同一源基线栅栏：若会话源已被外部替换、截断或原地改写（旧前缀与快照内容指纹不一致）且尚未由监视刷新提交新版本，`GetFileInfo` MUST 返回可静默丢弃的 `stale` 错误（`reason=file_view_unavailable`），不得返回按旧索引映射新字节构造的不一致快照。`GetSnapshot` 与 `workspace_snapshot` 等快照构造入口在源陈旧时 MUST NOT 调用 `resolve_anchor` 将持久化书签按新版本字节重定位；MUST 保留旧版本行号与旧行数，将已有锚点标记为悬空（`dangling=true`）且不改写持久化锚点，待 `CheckFileWatch` 刷新提交新版本后再按新内容解析。同一身份纯追加且旧前缀未改写时 MAY 继续服务旧快照。陈旧判定在元数据未变化时仅允许 O(1) 元数据检查，不得读取全文件。

#### Scenario: 陈旧源上 GetFileInfo 返回 stale

- **WHEN** 已打开日志在同 inode 上被外部改写/截断为不同内容，尚未触发 `CheckFileWatch` 刷新
- **THEN** `get_file_info` 返回 `stale` 错误且 context 包含 `fileId` 与 `reason=file_view_unavailable`
- **AND** 不返回陈旧行数与新字节混合的书签快照
- **AND** `CheckFileWatch` 刷新提交后 `get_file_info` 恢复并返回新行数与新版本元数据

#### Scenario: 陈旧快照不跨版本重定位书签

- **WHEN** 文件书签位于第 0 行，磁盘源被同 inode 改写为新内容且书签引文在新字节中位于其他行，尚未刷新
- **THEN** `GetSnapshot`/`workspace_snapshot` 中该文件书签 `line_index` 保持旧行号 0、锚点 `dangling=true`
- **AND** 快照的 `line_count` 保持旧版本行数，不混入新版本行数或新字节偏移
- **AND** 监视刷新提交后快照/`GetFileInfo` 按新内容解析书签并更新行号

#### Scenario: 安全追加仍可读取文件信息

- **WHEN** 已打开日志仅在同一 inode 尾部追加新行且旧前缀字节未改写，尚未触发监视刷新
- **THEN** `get_file_info` 成功返回旧快照行数与书签行号
- **AND** 刷新提交后返回包含新行的新版本快照

### Requirement: 索引/坐标命令共享源基线栅栏

匹配 rank 与坐标换算类会话命令（`get_search_match_index`、`get_search_match_physical`、`get_nearest_search_rank`、`get_nearest_search_rank_at_physical`、`get_search_matches_range`、`physical_to_visual_index`、`visual_to_physical_index`）MUST 与热路径内容读取共享同一源基线校验。若源文件被外部替换、截断或原地改写（旧前缀与快照内容指纹不一致）且监视尚未刷新，宿主 MUST 返回可静默丢弃的 `stale` 错误（带 `fileId` 与 `reason=file_view_unavailable`），不得返回基于旧行索引或旧匹配位图的坐标。仅同身份纯追加且旧前缀未改写时 MAY 继续服务旧快照；`CheckFileWatch` 刷新提交新源版本后 MUST 恢复并返回新坐标。元数据未变时仅允许 O(1) 检查。

#### Scenario: 同大小原地改写后刷新前拒绝旧坐标

- **WHEN** 已打开日志文件在同 inode 上被外部改写为同大小不同内容（搜索命中从第 0 行移动到第 2 行），尚未触发 `CheckFileWatch` 刷新
- **THEN** `get_search_match_index`、`get_search_match_physical`、`get_nearest_search_rank`、`get_nearest_search_rank_at_physical`、`get_search_matches_range`、`physical_to_visual_index`、`visual_to_physical_index` 均返回 `stale` 错误且 context 包含 `fileId` 与 `reason=file_view_unavailable`
- **AND** 不返回旧匹配行的物理或可视坐标

#### Scenario: 刷新提交后坐标命令恢复新版本坐标

- **WHEN** 上述陈旧状态下调用 `CheckFileWatch` 完成刷新并提交新源版本
- **THEN** `get_search_match_physical`、`get_search_matches_range` 与 `get_search_match_index` 返回新命中的第 2 行及其坐标
- **AND** `visual_to_physical_index` 恢复并返回新版本坐标

#### Scenario: 安全追加在刷新前保留旧坐标

- **WHEN** 已打开日志仅在同一 inode 尾部追加新行且旧前缀字节未改写，尚未触发监视刷新
- **THEN** 匹配 rank/范围命令继续基于旧快照服务，不包含尚未索引的新增匹配行
- **AND** 监视刷新提交后坐标命令返回包含新增匹配行的新版本坐标

### Requirement: 折叠显示命令共享源基线栅栏

折叠显示相关命令（`reveal_physical_line`、`set_hidden_run_expanded`、`collapse_all_hidden_runs`）MUST 与热路径内容读取共享同一源基线校验。源文件被外部替换、截断或原地改写且监视尚未刷新时，宿主 MUST 返回可静默丢弃的 `stale` 错误（带 `fileId` 与 `reason=file_view_unavailable`），不得返回基于旧显示布局的显示行索引或修改旧折叠状态；`CheckFileWatch` 刷新提交新源版本后 MUST 恢复。安全追加且旧前缀未改写时 MAY 继续基于旧快照服务。

#### Scenario: 同大小原地改写后刷新前拒绝折叠显示操作

- **WHEN** 已打开日志文件在同 inode 上被外部改写为同大小不同内容，尚未触发 `CheckFileWatch` 刷新
- **THEN** `reveal_physical_line`、`set_hidden_run_expanded`、`collapse_all_hidden_runs` 均返回 `stale` 错误且 context 包含 `fileId` 与 `reason=file_view_unavailable`
- **AND** 旧显示布局不被修改

#### Scenario: 刷新提交后折叠定位恢复

- **WHEN** 上述陈旧状态下调用 `CheckFileWatch` 刷新提交新源版本
- **THEN** `reveal_physical_line` 恢复并返回目标物理行在新显示布局中的显示行索引

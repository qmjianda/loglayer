# layer-stats-visual-reuse Specification

## Purpose
TBD - created by archiving change optimize-stats-visual-reuse. Update Purpose after archive.
## Requirements
### Requirement: 统计输入键精确覆盖实际依赖且排除视觉-only 字段

系统 MUST 为图层统计计算维护独立的统计输入键，键必须精确对应 `stats_matcher_for`、`level_config`、`compute_layer_stats_with_cancel` 实际读取的输入：源身份（generation、size、line_count、encoding、cutoff_bytes、content_fingerprint）、按原顺序的有效图层任务（`id`、`kind`、有效 `enabled`、LEVEL 的归一化 `levels`、非 LEVEL 的 `query` 与归一化 `regex`/`caseSensitive`/`wholeWord`、父过滤角色 `FILTER`/`LEVEL`）以及搜索输入（非空 `query` 的 `query`/`regex`/`case_sensitive`/`whole_word`）。键构建 MUST 与 `compute_layer_stats_with_cancel` 复用/抽取同一归一化 helper（同一份 `level_config`、`query` 与布尔配置、search 输入读取规则），禁止在键构建中维护第二份读取规则；键 MUST 使用结构化类型精确相等比较，或使用长度前缀/规范化 JSON 等确定性无碰撞编码，禁止用未转义分隔符拼接字段（如 `"a|b"` 与 `"a","b"` 碰撞）或截断哈希作为命中判断。键 MUST NOT 包含统计不读取的字段：`name`、`color`、`opacity`、`invert`、`pattern`、`isSearch`、JSON/渲染配置、`isLocked`、`isCollapsed`、`groupId`（除非其间接改变 `parse_layers` 折叠后的有效 `enabled`）、`isSystemManaged`（除非其改变有效 `enabled`）、搜索 `mode` 与 `include_hidden`。统计输入键 NOT 复用计划缓存键 `canonical_layers_key`；同一键 MUST 能证明对应逐字段相同的统计结果，任何实际影响统计的输入变化 MUST 使键不同。源身份字段的赋值必须覆盖当前所有源提交路径：打开、`CommitEncoding`、`CommitWatch`（append 走 `open_incremental`，rewrite/truncate/replace 走 `open_full*`）、`cutoff_view` 与重开/替换会话，且每次提交分配的新 generation 必须进入键。

#### Scenario: 视觉-only 字段变化保持统计键相同

- **WHEN** 对同一源、同一统计有效配置的图层与搜索，仅修改以下字段之一后计算统计输入键：图层的 `name`、`config.color`、`config.opacity`、`config.invert`、`config.pattern`、任意其他渲染/JSON 配置字段、`isLocked`、`isCollapsed`，或在不改变 `parse_layers` 有效 `enabled` 的父文件夹之间修改 `groupId`
- **THEN** 修改前后的统计输入键相等
- **AND** 调用 `compute_layer_stats` 对修改前后配置分别计算得到逐字段相同的结果（键集合、每个 `count` 与 20 项 `distribution`）
- **AND** 对自带 `query` 的普通渲染层（HIGHLIGHT/ROWTINT/JSON_FIELD_HIGHLIGHT 等）仅改视觉属性不会因计划缓存键忽略渲染层而被误判为需要重算或漏算

#### Scenario: 每个统计依赖字段变化使键不同

- **WHEN** 分别对非 LEVEL 图层修改 `query`、`regex`、`caseSensitive`、`wholeWord`（有效布尔值），对 LEVEL 图层修改 `levels`，对任一有效层修改有效 `enabled`、`id`、`kind` 或图层顺序，对搜索修改非空 `query`、`regex`、`case_sensitive`、`whole_word`，或使搜索从无/空 query 变为非空 query
- **THEN** 修改前后的统计输入键不相等
- **AND** 若修改造成有效图层任务被跳过/加入或父过滤链变化，修改后的统计结果与对修改后配置单独调用 `compute_layer_stats` 的结果逐字段一致

#### Scenario: 搜索 mode 与 include_hidden 变化不触发统计重算

- **WHEN** 保持源、图层和搜索 `query`/`regex`/`case_sensitive`/`whole_word` 不变，仅切换搜索 `mode`（`highlight`/`filter`）、`includeHidden`（`false`/`true`）或从 `None`/空 query 切换到空 query
- **THEN** 统计输入键相等（统计计算代码不读取这些字段）
- **AND** 统计不重算且复用结果与单独计算逐字段一致；当 `query` 非空时 `search` 统计键的计数/分布只由匹配配置决定，与 `mode`/`include_hidden` 无关

#### Scenario: LEVEL 配置归一化与边界语义精确一致

- **WHEN** LEVEL 图层的 `levels` 分别为：缺失、`null`、空数组、仅含非字符串或空字符串的数组、混合字符串/非字符串数组、含重复项的数组、显式默认 6 项列表、非数组（字符串/布尔/对象）
- **THEN** 缺失与 `null` 归一化为默认列表 `["INFO","WARN","ERROR","DEBUG","TRACE","FATAL"]` 且键相同；数组过滤掉非字符串与空字符串并保留顺序/重复；过滤后为空或非数组的 LEVEL 层被视为无任务（不按默认列表处理），其统计键不包含该任务
- **AND** 对每种情况实际计算的统计结果与上述 `level_config` 语义一致；从缺失/默认列表变为空数组或非数组、以及任一有效级别列表变化都会使键不同并触发相应重算（含仅重复项/顺序变化的保守重算）

#### Scenario: 源版本身份变化使键不同

- **WHEN** 同一会话的源版本因 watch `append`、`rewrite`/`truncate`、编码切换、`cutoff_bytes` 变化而更新，或文件被重新打开替换为新的会话/源
- **THEN** 新源身份的统计输入键与旧源不同（generation/size/line_count/encoding/cutoff_bytes/content_fingerprint 中任一变化均改变键或由新会话隔离；生产打开/编码切换/watch 提交均分配新 generation 并同步 `SourceFile.generation`/`Session.generation`，append 同时改变 size/line_count/content_fingerprint，rewrite/truncate 至少改变 generation 与行数/大小，编码切换改变 generation/encoding）
- **AND** 相同的图层与搜索配置在新源上不会命中旧源缓存，必须重新计算并返回与对新源单独计算逐字段一致的结果
- **AND** 磁盘已追加但 watch 尚未提交（`SafeAppend`）时会话快照未变，缓存结果仍对旧快照正确；Stale 检测则取消令牌、清缓存并拒绝复用/发布

#### Scenario: 键无碰撞且键相等可对拍统计结果

- **WHEN** 构造含分隔符/空串/Unicode 的 query、重复 id、父过滤层与搜索的配置矩阵，并比较统计输入键与 `compute_layer_stats` 输出
- **THEN** 任何键相等的一对配置（含仅视觉属性变化，或字段值如 `"a|b"` 与独立字段 `"a"`/`"b"` 的边界构造）返回的键集合、count 与 20 项 distribution 逐字段相等
- **AND** 每个统计依赖字段变化的键均不相等；键不以未转义分隔符拼接或截断哈希判定相等

### Requirement: 视觉-only 变更复用已完成统计且仍按既有语义发布事件

当统计输入键与同一会话、同一源版本上最近一次被接受并发布的统计结果相同时，宿主 `spawn_stats_job` MUST 复用该缓存结果，不得启动新的 `compute_layer_stats_with_cancel` 全文件扫描，也不得进入 `spawn_blocking` 扫描路径。复用路径 MUST 保持既有 `StatsFinished` 触发与发布语义：每次既有触发（`ApplyView`/`CommitPlan`、`SetDecorations`、`CommitEncoding`、`CommitWatch` 等调用 `spawn_stats_job` 的提交）仍异步发布一次 `StatsFinished`，不在提交处理函数内同步发送，不新增/删除事件种类或字段；事件 `stats` 的键集合、每个 `count` 与 20 项 `distribution` 浮点值 MUST 与上次结果及单独 `compute_layer_stats` 逐字段一致。命中路径同样 MUST 递增 `stats_seq`、取消旧统计令牌并安装新令牌，以便正确取消此前不同键的在途扫描/发布；命中 MUST NOT 修改/刷新缓存条目或维护时间戳（仅未命中且通过最终栅栏的结果才写入/覆盖缓存）。命中路径与未命中路径 MUST 共用同一最终栅栏/发布实现，不得复制两份栅栏逻辑。若首次统计尚在扫描、缓存尚未形成时发生视觉-only 变化，MUST 按既有取消语义取消旧任务并重新扫描最新配置（不做在途 same-key single-flight），旧任务不得发布，最终只发布最新正确结果；该在途场景不属于零扫描验收范围。

#### Scenario: 视觉-only 颜色、透明度与名称变化不触发扫描但发布正确事件

- **WHEN** 先对一个已打开文件执行 `apply_view`（含 HIGHLIGHT/ROWTINT 查询层及可选搜索）并等待首次 `StatsFinished`，随后分别仅修改图层 `color`、`opacity`、`name` 或保持同一配置重复调用 `apply_view`/`set_decorations`
- **THEN** 每个后续提交仍返回 RPC ack，并各自异步发布恰好一条 `StatsFinished`（事件次数与旧实现每次触发发布一次的语义一致，不因复用而抑制事件）
- **AND** 复用路径不调用 `compute_layer_stats_with_cancel`（确定性扫描钩子记录的扫描 installs/lines 计数不增加）
- **AND** 每条事件的 `file_id`/`stats` 键集合、`count` 与 20 项 `distribution` 与上次已接受结果/单独执行 `compute_layer_stats` 的结果逐字段完全相等

#### Scenario: 带计划相关层与搜索时视觉-only 仍复用统计

- **WHEN** 当前视图同时包含 LEVEL/FILTER、HIGHLIGHT 与 search，首次统计完成后仅修改 HIGHLIGHT 的 `color`/`opacity`/`name`（不改变任何统计输入键）
- **THEN** 计划缓存可继续命中且统计输入键不变，统计不启动新的全文件扫描
- **AND** 仍发布一次包含全部图层键与 `search` 键的 `StatsFinished`，所有计数与分布与首次/单独计算逐字段一致；不出现缺键、旧颜色/旧名称写入统计载荷或多余事件

#### Scenario: 无有效任务/空统计也能复用并保持空载荷事件

- **WHEN** 当前视图没有任何有效统计任务（空图层、全部禁用、空 query、非法配置或空搜索）并首次完成（空 `stats`）后，再发生仅视觉-only 变更
- **THEN** 后续提交仍按既有语义各异步发布一次 `StatsFinished` 且事件 `stats` 为空 map
- **AND** 不启动扫描/不进入并行线程池，也不因跳过任务而漏发事件

#### Scenario: 首次统计未完成时视觉-only 变化允许取消重扫且不发布旧结果

- **WHEN** 首次 `apply_view` 的统计扫描尚未完成（缓存为空，尚无已接受 `StatsFinished`）时，又提交仅视觉-only 的 `apply_view`（颜色/透明度/名称变化）
- **THEN** 该触发按未命中处理：取消前一个统计令牌并递增 `stats_seq`，启动对最新配置的新扫描（明确允许重扫，不做 same-key 在途 single-flight）
- **AND** 旧任务在检查点退出/被最终栅栏丢弃，不发布旧 `StatsFinished`；最终只发布最新配置的一条正确结果，其载荷与单独计算逐字段一致；完成后再次视觉-only 提交才走零扫描缓存命中

### Requirement: 统计依赖或源版本变化必须重算并返回正确新结果

当统计输入键与缓存不相等（任何实际影响统计的字段变化或源版本变化）时，宿主 MUST 视为未命中，按既有路径重新执行 `compute_layer_stats_with_cancel` 并通过统一最终栅栏以新结果更新缓存，不得返回、合并或保留旧缓存载荷。未命中/取消/过期/Stale 的结果未通过最终栅栏前不得写入或覆盖缓存；命中与未命中分支在最终锁内必须以当前会话重新计算/校验输入键与缓存条目匹配，不得直接使用触发时捕获的载荷绕过最终校验。

#### Scenario: 图层与搜索统计依赖变化产生正确新载荷

- **WHEN** 在已有缓存后分别修改非 LEVEL 的 `query`/`regex`/`caseSensitive`/`wholeWord`、LEVEL 的 `levels`、有效 `enabled`、`id`、`kind`、图层顺序，或搜索的 `query`/`regex`/`case_sensitive`/`whole_word` 并提交
- **THEN** 统计输入键变化，宿主启动新的统计计算（扫描钩子计数增加）
- **AND** 发布的新 `StatsFinished` 载荷与该新配置单独计算的 `BTreeMap<String, LayerStats>` 逐字段一致，旧 keys/count/distribution 不残留；被移除图层/搜索的键消失，新增/改名的 `search` 键按语义出现
- **AND** 将配置改回先前配置时不得使用过期条目误返回旧结果；单条缓存未命中则重算并返回正确值（允许保守重算）

#### Scenario: 源版本变化后不得复用旧缓存

- **WHEN** 缓存存在后文件发生 watch 追加、重写/截断、编码切换，或源版本/`cutoff_bytes` 变化，随后触发统计（包括仅视觉-only 的提交）
- **THEN** 源身份变化使统计输入键不匹配，宿主必须对新源版本重新计算并发布与新源内容/编码/行数一致的新统计，不得使用旧源缓存
- **AND** watch 刷新/编码切换的既有事件与 stats 事件序列保持正确；旧源版本缓存不泄漏到新版本

#### Scenario: 取消、过期或失败的计算不污染缓存

- **WHEN** 一次未命中计算被后续提交取消、因 `stats_seq` 过期被丢弃、因源基线 Stale 被拒绝、或因计算任务 join 失败而未发布
- **THEN** 该结果不发布 `StatsFinished`，也不写入或覆盖 `session` 的统计缓存（保留此前已接受的有效缓存或保持无缓存）
- **AND** 后续同键视觉-only 触发若此前存在有效缓存可正确复用；若无有效缓存则正常重算，不会取到被丢弃任务的部分或陈旧结果

#### Scenario: 源提交路径显式清理与键不匹配双重保障

- **WHEN** 执行 watch 追加/重写/截断成功提交、编码切换成功提交，或重开替换/关闭会话，且此前存在统计缓存
- **THEN** `CommitEncoding`/`CommitWatch` 成功提交路径、`cancel_session_jobs`、`take_session_cancel` 与 `source_baseline_state()` Stale 路径均清除或隔离旧 `stats_cache`；即使某路径未显式清除，源身份键不匹配也禁止复用
- **AND** `Session::install_layers` 更新图层时不得提前清除缓存（否则视觉-only `ApplyView`/`SetDecorations` 无法命中），是否复用只能由更新后的完整统计输入键与缓存键比较决定

### Requirement: 缓存有界、会话隔离与生命周期失效

统计缓存 MUST 仅存在于各自 `Session` 内，类型为 `Option<StatsCacheEntry { key: StatsInputKey, stats: BTreeMap<String, loglayer_protocol::LayerStatsDto> }>`，最多保留最近一次被接受发布的单条记录；仅由 `Session::open_with_progress` 的唯一字面量初始化为 `None`。内存占用 O(图层数) 且不缓存 `SourceFile`/源字节/位图/解码文本/行号/逐行匹配数据；不创建全局/跨会话缓存。缓存 MUST 在关闭/移除（`take_session_cancel`）、会话替换（`cancel_session_jobs`）、源基线 Stale（`source_baseline_state` 返回 Stale）、编码提交与 watch 刷新成功提交时清除或不可达（正确性另由源身份键不匹配保障），并在源版本/输入键变化时不可复用；不得影响快照、导出、搜索结果或其他会话/文件。

#### Scenario: 关闭、替换与 Stale 清理缓存且不发旧事件

- **WHEN** 缓存或统计任务存在时执行 `CloseFile`、用新会话替换同一 `file_id`（`CommitOpen`）、或 `source_baseline_state()` 检测到源 Stale（包括经任意读取/快照路径检测、之后未再触发新统计）
- **THEN** `take_session_cancel`/`cancel_session_jobs`/Stale 路径取消并取走统计令牌，同时清除该会话的统计缓存
- **AND** 后续请求不能复用旧缓存；进行中的旧统计/命中发布任务不得发出旧文件/旧会话/旧源版本的 `StatsFinished`，不产生 panic/死锁/线程泄漏，新会话只使用自己的缓存

#### Scenario: 多会话/多文件隔离与快照导出不受影响

- **WHEN** 同一宿主同时打开多个文件或先后关闭/重开不同文件，各会话交替执行视觉-only 与依赖变化提交；同时执行快照/导出/搜索/读行
- **THEN** 每个会话只命中自身源版本与自身图层/搜索输入的缓存，不串扰其他文件/会话；不同源/不同配置结果不混合
- **AND** 快照、导出、搜索结果与可见行读取行为在有无缓存时完全一致，不读取/修改统计缓存，不新增事件

#### Scenario: 缓存内存上界与不保留源内容

- **WHEN** 对包含数百万至数千万行的文件重复执行视觉-only 与依赖变化触发
- **THEN** 每会话统计缓存只保留一个输入键与 O(任务数) 的 `LayerStatsDto` map（每任务 20 个 f64 分布），不随文件大小/行数增长，也不保存源字节、解码行或匹配集合
- **AND** 缓存被替换/清除/会话丢弃后不再被引用，连续触发不累积历史缓存条目

### Requirement: 保留 stats_seq、取消令牌、锁内发布与竞态栅栏语义

缓存复用 MUST 保持第 2 轮统计任务全部并发语义：`spawn_stats_job` 每次触发（命中或未命中）在会话锁内取消旧 `stats_cancel`、递增 `stats_seq` 并安装新令牌；命中路径必须通过轻量异步任务在会话锁内完成最终校验与 `StatsFinished` 发布，校验顺序为当前会话身份/`ptr_eq` → `stats_seq` → `source_baseline_state()` 非 Stale → 令牌未取消 →（防御性）当前统计输入键与缓存条目仍匹配，然后在同一会话锁内 `emit_rpc_event` 并仅在 seq 匹配路径清空本次令牌（不误清后来任务安装的令牌）。命中/未命中 MUST 调用同一最终栅栏发布 helper；命中分支最终锁内重新读取当前 `stats_cache` 载荷，不得使用触发时旧载荷直接发布。关闭/替换/Stale 取消令牌路径保持有效。事件在异步发布意义下每次未被取代的触发最多发布一次、未被取代时恰发布一次；快速连续触发时仅最终有效触发的事件可见，过期/被取消任务不得发布旧/错结果，不产生重复/遗漏事件。

#### Scenario: 快速连续视觉-only 与依赖变化触发只发布最新结果

- **WHEN** 在同一会话上快速连续触发多个 `apply_view`/`set_decorations`（包含命中缓存的视觉-only 提交与未命中的扫描提交，例如缓存键 K0 命中与不同键 K1 扫描交错）
- **THEN** 每次新触发取消前一个统计令牌并递增 `stats_seq`；被取代的命中发布任务或在途扫描不能发布事件
- **AND** 最终只发布与最后一次有效提交配置一致的 `StatsFinished`，载荷与单独执行该最后配置的结果逐字段一致；此前不同键扫描被正确取消，不会在命中/最新提交后发布旧载荷

#### Scenario: 命中任务发布前与新提交/关闭/替换/Stale 竞争

- **WHEN** 缓存命中任务已完成初始触发并暂停在最终发布前（确定性测试屏障），此时分别发生新的 `apply_view`、`CloseFile`、新会话替换或源基线 Stale 检测
- **THEN** 命中任务在最终锁内看到 `stats_seq` 不匹配/会话不存在/`ptr_eq` 失败/Stale/令牌已取消时丢弃，不得发布旧 `StatsFinished`、不得清除或覆盖新任务令牌/新会话状态
- **AND** 若命中任务先取得最终锁且所有栅栏通过，其事件在锁内先于后续提交发出（提交尚未递增 seq）；随后提交再按自身输入键处理，事件顺序不出现“新提交之后发布旧结果”

#### Scenario: 完成后令牌清理与事件异步顺序语义保持

- **WHEN** 命中路径或未命中路径成功在锁内发布 `StatsFinished` 并清空本次 `stats_cancel`
- **THEN** 仅当 `stats_seq` 仍等于本任务 seq 时清空令牌；并发新 `spawn_stats_job` 安装新令牌必须先在同一会话锁内递增 seq，不存在旧任务误清后来令牌的竞态
- **AND** 事件由异步任务发布（不在提交处理函数内同步 emit），事件结构仍为 `RpcEventKind::StatsFinished { file_id, stats }`；既有测试钩子（发布暂停/完成通知）在命中路径同样可确定性暂停测试且 release 构建无额外热路径开销

#### Scenario: 命中与未命中统一最终栅栏且命中不写缓存

- **WHEN** 同一缓存命中路径与未命中扫描路径各自完成结果准备，或命中任务最终锁内发现当前统计输入键/缓存条目不匹配（被清理或替换）
- **THEN** 两条路径经过同一最终发布 helper 的会话身份/ptr_eq、`stats_seq`、源基线、令牌、当前输入键及缓存匹配校验，再在同一会话锁内发布与清理令牌
- **AND** 命中成功不写入/不修改 `stats_cache`（只有未命中被接受结果写入）；命中在最终锁发现缓存缺失/键不匹配时丢弃不发布，不使用触发时捕获的旧载荷，不留下脏令牌

### Requirement: 性能与内存验收目标及协议不变

视觉-only 复用路径 MUST 跳过全文件统计扫描并接近仅 `apply_view` ack 的开销；真实 1.3GB/22,919,353 行 fixture（release、默认 worker=4，首次 `StatsFinished` 已完成后的缓存命中场景）上，单 HIGHLIGHT 及带 LEVEL+search 的视觉-only 颜色/透明度/名称变化与相同配置重复 `apply_view` 的 `ackToStats` 延迟 MUST 相对 Phase 1 基线（单 HIGHLIGHT 约 0.85–0.92s/3.29–3.66 CPU 秒，带 LEVEL+search 约 1.18–1.46s/4.73–5.85 CPU 秒；前置 run 最低约 0.7s/2.7 CPU 秒）降低至 ≥10×（目标 ≤50ms），宿主进程 CPU 消耗 MUST 相对基线降低至 ≥10×（目标 ≤100ms），且 `apply_view` ack 不回归；依赖变化仍必须实际计算并返回正确结果。首次扫描未完成时的视觉-only 变化按 Non-Goal 允许取消重扫，不纳入零扫描目标。性能目标不得写成脆弱的绝对耗时单测断言；测试以确定性扫描/计算计数钩子（仅 `#[cfg(test)]` 编译、不污染 release 热路径）、事件载荷/对拍验证，性能以可复现临时基准脚本记录原始同轮旧/新数字。协议 DTO、生成类型、前端消费与公共统计 API 语义 MUST 不变，不新增/删除事件/错误码/字段。

#### Scenario: 1.3GB 视觉-only 基准达到接近零扫描

- **WHEN** 按 Phase 1 相同环境/fixture/协议脚本先等待首次 `StatsFinished` 完成，再测量 `color`/`opacity`/`name` 视觉-only 变化、同配置重复 `apply_view`，以及 `query`/search/LEVEL 真实依赖变化
- **THEN** 视觉-only 缓存命中场景每次仍收到一条正确 `StatsFinished`，其 `ackToStats` 延迟达到 ≥10× 改善（目标 ≤50ms），宿主 CPU 窗口达到 ≥10× 降低（目标 ≤100ms），`ackMs` 与无缓存计划命中基线同量级不回归
- **AND** 依赖变化场景仍产生与单独计算一致的新载荷（不得因缓存返回旧结果）；Phase 2 同轮旧/新原始延迟/CPU 数字与命令记录在 `design.md` 或 `docs/BENCHMARKS.md` 的新章节（对 `docs/BENCHMARKS.md` 仅最小 append，保留既有全部内容，不覆盖/重排第 1–9 轮未提交改动），临时脚本/fixture 不提交

#### Scenario: 协议、前端与既有行为无变化

- **WHEN** 运行 `cargo test --workspace`、`cargo check --workspace`、`npm run protocol:check` 并检查前端调用方
- **THEN** 全部既有与新增测试通过，协议生成类型无漂移，前端无需改动即可继续消费 `statsFinished`
- **AND** 不新增 RPC 命令/事件种类/字段/错误码，不修改 `access.rs`/`rpc.rs`/无关 OpenSpec/第 1–9 轮未提交改动；不升版本号、不发布、不 commit、不 archive

#### Scenario: 确定性测试计数与无耗时阈值

- **WHEN** 在单元测试中执行视觉-only 缓存命中与依赖变化提交（使用现有/扩展的 `#[cfg(test)]` 测试钩子）
- **THEN** 命中路径可确定性断言未进入统计计算/扫描（宿主统计计算计数与核心 `install_calls`/`lines_scanned` 不增加），仍收到逐字段一致的事件；依赖变化路径计数增加
- **AND** 测试钩子仅测试编译、按源/文件/seq 隔离并复位，release 无额外热路径开销；测试不以绝对耗时/sleep 作为通过条件


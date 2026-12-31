# layer-stats-performance Specification

## Purpose
TBD - created by archiving change optimize-layer-stats-performance. Update Purpose after archive.
## Requirements
### Requirement: 图层统计并行与串行结果逐字段等价

`compute_layer_stats` MUST 在保持既有统计语义与返回值完全不变的前提下使用受控并行扫描：按 `SourceFile` 稀疏块切分（复用 `source.chunk_ranges_from(0)` 的 `line_start`/`line_end`/`bytes` 与 `chunk_iter` 行遍历语义，行号 0-based），在配置的引擎线程池（`loglayer_core::parallel::install` / `current_worker_limit`）上逐块扫描并在块间归并。并行实现（worker > 1）与串行实现（worker = 1 或不并行基线）对同一源、图层与搜索配置 MUST 返回逐字段一致的 `BTreeMap<String, LayerStats>`：键集合与顺序、每个图层的 `count`、`distribution` 长度 20 及每个 `f64` 桶值完全相同。统计匹配 MUST 继续按源编码解码后的文本执行（含 CRLF 行尾 CR 去除、行首 BOM 保留、超长行、末尾无换行、空文件、UTF-8/UTF-16/GBK 等多编码），不得因并行/分块改变行号、匹配结果或桶归属。

#### Scenario: 多编码与行边界下并行结果与串行一致

- **WHEN** 对同一批源（覆盖 UTF-8、GBK、UTF-16 LE/BE、CRLF/LF、行首 BOM、末尾无换行、空文件、仅 BOM 文件与包含超长行的文件）分别以 worker=1 与 worker>1 调用 `compute_layer_stats`
- **THEN** 两次返回的键集合、每个键的 `count` 与 20 项 `distribution` 逐字段完全相等
- **AND** 超长行不被截断或错误切分，CRLF 行尾 CR 不参与匹配，行首 BOM 与锚定正则匹配语义与单线程基线一致
- **AND** 分块展开的 `(line_index, bytes)` 序列与 `source.raw_lines()` 逐项逐一一致：首块从 `bom_len` 起但保留行首 BOM 内容，UTF-16 双字节换行不误切，末尾无换行行与跨块超长行归属正确，每块行数等于 `line_end - line_start`、无重复/漏行/错行号，空文件与仅 BOM 文件均为 0 块 0 行

#### Scenario: 父过滤、启用/禁用图层与搜索统计一致

- **WHEN** 图层同时包含启用的 FILTER、LEVEL、HIGHLIGHT、ROWTINT、禁用的 FILTER 与缺失 id/空查询图层，并带有非空搜索配置
- **THEN** FILTER/LEVEL 统计同时满足其所有前置启用 FILTER/LEVEL 父条件并作为后续图层父条件；HIGHLIGHT/ROWTINT 统计受前置过滤约束但不作为后续图层父条件；禁用、缺失 id、空查询或正则编译失败的图层不出现
- **AND** 非空合法搜索以 `search` 为键输出无父过滤的独立统计，空查询搜索不产生 `search` 键
- **AND** worker=1 与 worker>1 的上述所有结果逐字段一致

#### Scenario: 无任务与禁用全部图层不触发扫描

- **WHEN** 图层为空、全部禁用/无有效查询，且搜索为空或未配置
- **THEN** 返回空 `BTreeMap`，不启动分块扫描或并行任务
- **AND** 当没有任何有效任务时即使提供已取消令牌也不产生统计结果或部分键

#### Scenario: 20 桶公式与边界精确等价

- **WHEN** 统计源包含可被匹配的行并分别位于首行（line_index=0）、桶边界行、末行（末尾无换行）以及总行数为 0 的空源
- **THEN** 每行归属桶严格按 `((line_index as u128) * 20 / total_lines.max(1) as u128).min(19)` 计算，其中 `line_index` 为 0-based 物理行号、`total_lines` 为 `source.line_count()`
- **AND** 分块计算（`line_start` 为块首行号、`line_end` 为独占末行号）归并后的 20 桶计数与串行整文件扫描完全相同，不依赖块数量或线程调度
- **AND** 分布按最大桶归一化为 `bucket / max_bucket`；无匹配或最大桶为 0 时返回 20 个 `0.0`，非零分布长度恒为 20

### Requirement: 统计任务协作式取消与过期任务早停且不发布

统计计算 MUST 支持协作式取消（基于既有 `CancelToken`），在任务开始、每个分块边界以及扫描行循环的固定间隔检查点（不超过每 1024 行或每块先到者）检查取消状态；令牌已取消时 MUST 返回 `Err(CoreError::Cancelled)` 且不得返回/发布部分结果。宿主 `spawn_stats_job` MUST 为每个会话维护当前统计取消令牌并覆盖完整生命周期：每次新的统计触发（`ApplyView`/`SetDecorations`/编码或监视刷新提交等既有触发点）在递增 `stats_seq` 前取消上一个统计令牌并安装新令牌；会话关闭/移除（`take_session_cancel`）、旧会话替换（`cancel_session_jobs`）与源基线检测为 Stale（统一定义点 `Session::source_baseline_state()` 返回 Stale 时立即取消并取走令牌，即使之后未再触发新统计）MUST 取消当前统计令牌。既有 `stats_seq`、会话身份与源基线栅栏 MUST 保留作为发布前最终防线：只有令牌未取消、`stats_seq` 未过期、仍为当前会话且源基线非 Stale 的最新结果才能发布 `StatsFinished`；最终检查（含 `stats_seq`、Stale 与令牌状态）与 `StatsFinished` 事件发送 MUST 在同一会话锁临界区内原子完成，禁止在释放会话锁后再发送事件，避免新提交先递增 `stats_seq` 后旧事件仍被发布。

#### Scenario: 预取消令牌立即取消且不扫描

- **WHEN** 以已调用 `cancel()` 的 `CancelToken` 触发统计计算
- **THEN** 计算在开始阶段即返回 `Cancelled`（不执行整文件扫描），不返回任何部分图层统计
- **AND** 宿主侧对应任务不发布 `StatsFinished` 事件

#### Scenario: 扫描中取消在检查点提前退出且不发布

- **WHEN** 统计任务在扫描大文件过程中收到取消（通过确定性测试钩子在扫描到指定行/块时触发 `cancel()`，不依赖 sleep 或耗时阈值）
- **THEN** 任务在当前分块边界或不超过 1024 行的检查点观察到取消并返回 `Cancelled`，扫描行数/块数严格小于全量（不等待整份文件扫描完成）
- **AND** 不发布 `StatsFinished`，不返回部分 `LayerStats`，不修改会话既有统计状态

#### Scenario: 快速连续切换视图只发布最新统计

- **WHEN** 同一会话快速连续触发多次图层/搜索/装饰层变化（例如 4 次不同查询的 `apply_view`），每次触发都在上一次统计完成前提交
- **THEN** 每个新触发取消此前统计令牌；旧任务在检查点退出或被丢弃，不得发布 `StatsFinished`；最终只发布与最后一个有效视图/搜索配置一致的 1 条 `StatsFinished`（`stats_seq` 最新且未过期）
- **AND** 最终事件的图层 id、计数与 20 桶分布与单独执行最后一次视图的结果逐字段一致；事件结果不得混合任何旧视图的图层或计数

#### Scenario: 关闭、替换会话与过期栅栏仍生效

- **WHEN** 统计计算进行中会话被关闭/移除（`CloseFile`）、被新会话替换（`CommitOpen` 替换旧会话）、文件源基线变为 Stale，或任务完成时 `stats_seq` 已被后续提交递增
- **THEN** `take_session_cancel`、`cancel_session_jobs` 与 `source_baseline_state()` 返回 Stale 时均取消并取走统计令牌；旧任务被取消并在检查点退出（若已进入完成收尾则由会话身份/`stats_seq`/Stale/令牌栅栏拒绝发布）
- **AND** 即使源变 Stale 后没有任何新的统计触发，只要任一读取/快照路径调用到 `source_baseline_state()` 检测出 Stale，进行中的旧统计任务即被取消并在检查点退出
- **AND** 不向旧文件/旧会话发布 `StatsFinished`，不产生 panic、死锁或线程泄漏

#### Scenario: 旧结果收尾与新提交竞争时不在提交后发布旧事件

- **WHEN** 旧统计任务已完成计算并进入最终检查/发布收尾，同时或随后有新的视图/装饰层/搜索提交递增 `stats_seq` 并取消旧令牌（使用确定性屏障分别在旧任务取得发布锁之前/之后调度两种顺序）
- **THEN** 最终检查与 `emit_rpc_event` 在持有同一会话锁期间完成：若新提交先获锁递增 `stats_seq`，旧任务随后看到 `stats_seq` 不匹配而丢弃；若旧任务先获锁且 `stats_seq` 仍匹配，旧事件在锁内先发出后才轮到新提交提交新视图
- **AND** 新视图提交返回之后不得再发出任何旧视图的 `StatsFinished`；旧结果不覆盖新状态，事件流与结果只反映提交顺序上合法的视图

#### Scenario: 完成后清空令牌不误清并发安装的新令牌

- **WHEN** 统计任务成功发布 `StatsFinished` 并在锁内清理本次 `stats_cancel`，同时另一提交尝试安装新统计令牌
- **THEN** 新 `spawn_stats_job` 必须取得同一会话锁并递增 `stats_seq` 后才安装新令牌；旧任务仅在锁内且 `stats_seq` 仍等于本次任务时清空 `stats_cancel`（无需 `CancelToken` 实现 `PartialEq`）
- **AND** 不存在旧任务清掉新令牌的竞态；若 `stats_seq` 已变化则旧任务不得修改 `stats_cancel`

### Requirement: 统计结果与 statsFinished 事件语义及协议保持不变

并行化与取消改造 MUST NOT 改变 `StatsFinished` 事件的结果内容、触发条件与对外协议：事件仍为 `RpcEventKind::StatsFinished { file_id, stats }`，`stats` 以启用且有有效查询/等级的图层 id 及非空搜索的 `search` 为键，`count` 与 `distribution` 字段及数值语义不变；触发点仍限于既有视图/搜索/装饰层/编码/监视刷新提交路径，异步发布时机语义保持（最新有效统计完成后发布）；不新增/删除协议字段、不修改生成类型或前端消费逻辑，不改变 `stats_seq` 的过期丢弃语义。工作区中只存在与既有基线一致的 `statsFinished` 事件，不引入额外事件或错误码。

#### Scenario: 事件载荷与既有基线一致

- **WHEN** 通过宿主对同一文件/图层/搜索执行既有 `apply_view`、`set_decorations`、编码切换或监视刷新提交路径
- **THEN** 订阅端收到的 `StatsFinished` 事件 `fileId` 匹配，`stats` 键集合、每个 `count` 与 20 项 `distribution` 与改造前的单线程实现逐字段一致
- **AND** 移除图层或清空搜索后对应键从事件 `stats` 中消失，不保留陈旧条目；搜索键仍为 `search`

#### Scenario: 协议、生成类型与前端无变化

- **WHEN** 运行协议类型生成/校验（`npm run protocol:generate -- --check` 等效校验或 `npm run protocol:check`）并检查前端调用方
- **THEN** `crates/loglayer-protocol` 生成类型无漂移，`frontend/src` 无需改动即可继续消费 `statsFinished`
- **AND** 不新增 RPC 命令、事件种类、字段或错误码，不改变前端信号/状态语义

### Requirement: worker 上限约束与并发隔离

统计并行 MUST 复用 `loglayer_core::parallel` 配置的引擎线程池与 `configure_worker_limit` 上限（1..=32），不得绕过限制自建额外线程池或全局 Rayon 池并发；实际并行线程数 MUST NOT 超过当前生效 worker 上限。`worker=1` 时 MUST 退化为顺序逐块扫描且结果/取消语义与多 worker 一致。多个并发统计任务或运行中切换 worker 配置 MUST 互不串扰、无死锁，不共享可变统计累加状态。

#### Scenario: worker=1 与多 worker 上限生效

- **WHEN** 分别以 `configure_worker_limit(1)`、`configure_worker_limit(4)`（宿主默认）与 `configure_worker_limit(16)` 对同一大源执行统计
- **THEN** worker=1 按单线程顺序完成，结果与多 worker 逐字段相等；worker>1 实际并发不超过配置上限
- **AND** 在运行中切换 worker 配置时，已运行任务正常完成（或按取消语义退出），后续任务使用新上限，不出现死锁或结果串扰

#### Scenario: 并发统计任务结果隔离

- **WHEN** 同一进程内同时启动多个不同图层/搜索配置的统计任务（对应不同会话或不同视图）
- **THEN** 每个任务只返回自身图层/搜索配置对应的统计结果，不因共享累加器/临时状态与其他任务混合
- **AND** 取消其中一个任务不影响其他任务的正确性与完成；宿主的 `spawn_stats_job` 不因并发任务堆积导致超过 worker 上限的扫描线程

### Requirement: 统计计算内存有界

统计并行扫描 MUST NOT 按行数或文件字节数累积逐行数据、解码字符串或匹配结果：每行仅临时解码并更新固定大小累加器，块间归并仅合并计数与 20 桶数组（每任务固定 `count: u64` + `[u64; 20]` 量级）。并发任务与取消中的旧任务 MUST 在退出/被丢弃后释放其块缓冲，不得保留完整文件副本或随文件行数线性增长的中间集合。

#### Scenario: 大文件与多任务内存不随行数线性增长

- **WHEN** 对包含数百万至数千万行的大文件执行统计（单次与快速连续触发多次）
- **THEN** 新增堆内存与文件行数/匹配行数无关，仅与分块累加器、活动 worker 数量及临时行解码缓冲相关，不复制整份源字节或收集全部匹配行
- **AND** 取消/过期的旧任务退出后释放其累加与块遍历状态；内存占用不随连续切换次数无界累积

#### Scenario: 不持有跨行内容或部分结果

- **WHEN** 统计任务被取消或某个分块返回 `Cancelled`
- **THEN** 不汇总、不保留该任务的部分计数，直接丢弃并返回 `Cancelled`，不向调用方暴露部分 `BTreeMap`


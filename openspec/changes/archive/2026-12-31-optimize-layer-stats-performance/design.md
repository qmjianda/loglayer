## Context

现状（`crates/loglayer-local/src/host.rs` 约 795 行、`crates/loglayer-core/src/stats.rs`）：

- 每次 `CommitOpen`/`CommitPlan`（视图/搜索/装饰层）/`CommitEncoding`/`CommitWatch`/`ApplyView` 等提交后，`spawn_stats_job` 递增 `session.stats_seq`，克隆 `source/start/layers/search_config`，用 `tokio::spawn` + `spawn_blocking` 调用 `loglayer_core::stats::compute_layer_stats`，完成后仅在发布前校验会话身份与 `stats_seq`，过期结果丢弃。
- `compute_layer_stats` 当前是单线程 `for (line_index, bytes) in source.raw_lines()`：每行 `source.decode_cow(bytes)`（去除 CR），对全部已编译 matcher 逐个 `matches_text`，再按 `((line_index as u128) * 20 / max(line_count,1)) .min(19)` 更新 `tasks.len() × 20` 桶；FILTER/LEVEL 作为后续图层父条件、渲染层不作为父条件，搜索以 `search` 键独立统计；禁用/空 id/空查询/非法正则跳过。任务为空时不扫描直接返回空 `BTreeMap`。
- 旧实现没有任何取消机制：`stats_seq` 只在算完后丢弃结果，计算本身仍跑完整文件。快速切换视图/搜索/重开文件会让多个整文件扫描并发堆积占用 CPU 与 Tokio blocking 线程。
- `crates/loglayer-core/src/cancel.rs` 已提供 `CancelToken`（`new/cancel/is_cancelled/check`，`Arc<AtomicBool>` 粘性取消，`check()` 返回 `CoreError::Cancelled`）；`crates/loglayer-core/src/parallel.rs` 提供受控 Rayon 池 `configure_worker_limit(1..=32)`、`current_worker_limit()` 与 `install(f)`（在配置的引擎池中执行并行迭代，未配置时沿用默认池）；宿主启动默认 worker=4。
- `SourceFile` 已有稀疏块 API：`chunk_ranges_from(0) -> Vec<ChunkRange { line_start, line_end, bytes }>`（`line_start` 为 0-based 首行号、`line_end` 为独占末行号，首块从 `bom_len` 起，空/仅 BOM 源无块）、`SourceFile::chunk_iter(chunk, line_start, line_break)`（与 `RawLineIter::from_start` 共用 `find_break` 行切分，行号从 `line_start` 开始）、`decode_cow`/`line_content_bytes` 与 `raw_lines` 共享 CR/编码语义。现有 `layers.rs`/`search.rs` 已使用同一块 API + `parallel::install` 做并行扫描。
- 约束：保持 `StatsFinished` 事件结果（图层 id/count/20 桶分布、父过滤、search、编码/换行/CRLF/Unicode 语义）完全一致；不改协议/生成类型/前端；不改 `access.rs`/`rpc.rs`；不触碰工作区第 1 轮未提交改动；不升版本号、不发布。

### 基线测量（Phase 1，真实执行，临时 benchmark 已清理）

环境：WSL Linux，CPU Intel Core i5-13400（16 逻辑线程，8 核），内存 11GiB，`/tmp/opencode/large_test.log` 1.3GB（1,311,409,579 字节）/ 22,919,353 行，release 构建；宿主默认 worker=4。测量为改造前当前实现，未修改仓库代码。

**核心 `compute_layer_stats` 直接调用（临时独立 Cargo 项目以 path 依赖 `loglayer-core`，mmap 打开耗时 303.3ms，每场景连续 3 次）：**

| 场景 | 3 次耗时（ms） | 平均 | 吞吐 | 结果 |
|:-----|:---------------|-----:|-----:|:-----|
| HIGHLIGHT 查询 `ERROR`（大小写不敏感字面量） | 2968.38 / 2952.49 / 2962.91 | 2961.3ms | 422.3 MB/s（7.74 Mlines/s） | h1=3,819,892，20 桶 |
| FILTER `ERROR` + LEVEL(ERROR,WARN) + HIGHLIGHT `Database` + search `connection` | 4879.18 / 4849.91 / 4878.89 | 4869.3ms | 256.8 MB/s（4.71 Mlines/s） | 4 个 matcher，各 3,819,892 |
| 全无匹配 HIGHLIGHT `ZZZ_NO_SUCH_TOKEN_9F3A` | 2836.20 / 2829.21 / 2837.59 | 2834.3ms | 441.3 MB/s（8.09 Mlines/s） | h3=0，20 个 0 桶 |

并发 4 个任务（模拟快速切换产生 4 份未取消统计任务，4 线程并发跑同一源）：job0 HIGHLIGHT 3184.9ms、job1 FILTER+LEVEL+search 5093.4ms、job2 全无匹配 3072.4ms、job3 HIGHLIGHT 3182.2ms；总墙钟 5093.7ms。虽然仅最后 job3 结果会被 `stats_seq` 接受，其余 3 个任务仍完整扫描了整份文件。

**宿主完整 RPC 路径（`target/release/loglayer` + 临时 Node WebSocket 驱动，同样 1.3GB 文件，worker 默认 4）：**

- `open_file` 445.3–472.1ms（22,919,353 行）；打开完成事件 20 条，打开路径本身不发布 `statsFinished`（既有语义）。
- 单次 `apply_view` HIGHLIGHT `ERROR`：RPC ack 3.3ms，ack 后 3016.4ms 收到 `statsFinished`（总计 3019.7ms），宿主进程 CPU 消耗 3010ms，`h1.count=3,819,892`。
- 连续快速 4 次 `apply_view`（`ERROR`→`Database`→`INFO`→`WARNING`）：4 次 ack 耗时 `[12, 49.5, 44.5, 51.5]ms`（合计 157.5ms）；ack 后 3231.9ms 收到最终 `statsFinished`，之后 `statsFinished` 事件数 = 1（仅最后 `b3`，count=3,819,892，`stats_seq` 栅栏丢弃旧结果）；但宿主进程在该期间 CPU 消耗 13040ms（单次基线 3010ms 的 ~4.3 倍），随后 2s 仍有 260ms CPU 尾部消耗——真实证明 3 个旧统计任务仍在跑完整文件扫描，只是结果被丢弃。

上述原始数字作为改造前后对比基线；Phase 2 实现后在相同 fixture/口径复测 worker=1/4/16 与快速切换场景，并将最终结果记录到 `design.md` 或 `docs/BENCHMARKS.md`（注意不覆盖已有未提交改动）。

## Goals / Non-Goals

**Goals:**

- 在不改变任何统计结果字段、匹配/编码/父过滤/搜索/20 桶语义的前提下，按 `SourceFile` 稀疏块受控并行扫描，复用 `loglayer_core::parallel` 与 worker 上限。
- 为统计计算增加协作式取消，宿主持有每会话统计取消令牌并在新触发/关闭/替换/失效时取消旧任务；取消/过期任务在有限检查点提前退出且不发布部分结果。
- 保留 `stats_seq` + 会话身份 + 源基线栅栏作为最终防线，保持 `StatsFinished` 触发点、事件时机语义与协议/前端不变。
- 内存有界：不按行数累积内容/匹配；并发旧任务快速释放。
- 提供可自动验证的并行/串行对拍、取消/过期、worker 上限、事件语义测试与可复现性能口径。

**Non-Goals:**

- 不改变统计匹配语义、图层模型、父过滤规则、搜索配置解析、20 桶公式或分布归一化。
- 不修改 RPC 协议/生成类型/前端消费逻辑，不新增 RPC 命令/事件/错误码。
- 不优化 `compute_plan`/`search`/`render`/工作区搜索/级别统计（`get_log_level_stats`）等其他扫描路径；不引入持久化统计缓存或新外部依赖。
- **明确排除**：`GetLogLevelStats` / `loglayer_core::layers::count_log_levels`（`layers.rs:1322` 的另一条单线程整文件 `raw_lines` + 正则 captures 扫描路径，前端当前未见调用）不在本轮范围，后续单独评估。
- 不改变 `open_file` 等路径的统计触发点（包括当前打开完成不发 `statsFinished` 的行为）。
- 不调整 worker 配置默认值/CLI；不提供统计进度事件。

## Decisions

### 1. 采用稀疏块并行扫描 + 块间整数归并

- 在 `compute_layer_stats` 内保留现有 task/matcher 构建逻辑（`stats_matcher_for`、父过滤链、search 虚拟任务、跳过规则）完全不动；仅将逐行扫描改为：
  - 若 `tasks.is_empty()` 直接返回空 `BTreeMap`（不装线程池）。
  - `let total_lines = source.line_count().max(1) as u128; let ranges = source.chunk_ranges_from(0);`（空源 blocks 为空）。
  - 用 `crate::parallel::install(|| ranges.par_iter().try_fold(...).try_reduce(...))` 或等价 `try_fold/try_reduce`（`rayon::prelude::*`）逐块扫描并归并；每个分块对每个 task 维护 `count: u64` 和 `buckets: [u64; 20]`，块内逐行：
    - `for (line_index, bytes) in SourceFile::chunk_iter(range.bytes, range.line_start, lb)`（使用 `source.index.line_break`，行号全局 0-based）。
    - 对每行只解码一次：`let text = source.decode_cow(bytes);`，再按现有 matcher 顺序更新复用的 `matched: Vec<bool>`，再按现有 task 规则累加 `counts`/`buckets`。
    - 桶号严格使用 `(((line_index as u128) * 20) / total_lines).min(19) as usize`，与单线程实现逐字一致；不使用浮点累计，只在最终一次性按最大桶归一化生成 `distribution`。
  - 归并仅做整数向量逐元素相加（`u64` 加法交换结合，结果与线程调度无关）；最终把归并后的 `counts`/`buckets` 映射为 `BTreeMap<String, LayerStats>`，与现有结尾逻辑完全一致。
- 选择按**块**并行而不是按 matcher 并行：每行只解码一次，所有 matcher 共享同一 `Cow<str>`；块数随文件大小增长（稀疏检查点约 1MiB/块，1.3GB 约 1251 块），足以喂饱 worker 上限 1..=32；小文件/单块文件仍只做一次任务投递（`install` 内单块执行，无额外并行收益但开销可忽略）。按 matcher 并行会重复解码/需要共享逐行文本同步，且 worker 上不去时更差。
- 理由：`decoded text` 路径对 UTF-8 是零拷贝借用（`decode_cow`），主要成本是逐行 regex/matcher 与单线程串行；块并行直接放大现有扫描吞吐，同时完全复用 `SourceFile` 已验证的稀疏块/行边界语义，无需改动 `raw_lines` 或索引。
- **分块语义已写小验证确认（Phase 1 临时程序，已清理）**：对 `empty`、`bom_only`、CRLF 多块+末尾无换行（250,001 行/5 块）、UTF-8 BOM 多块（120,000 行/2 块）、跨 2.4MB 单个超长无换行行（52 行/2 块）、UTF-16LE 多块（200,000 行/9 块）、GBK 多块（150,000 行/3 块）逐一比较 `source.raw_lines()` 与拼接 `source.chunk_iter(range.bytes, range.line_start, lb)` 的 `(line_index, bytes)` 全量序列：**全部逐字节、逐行号完全一致**，且每块实际行数 `== line_end - line_start`、首尾 `line_start/line_end` 连续覆盖 `[0, line_count)`、空/仅 BOM 源均 0 块 0 行。实现时仍需保留该对拍为正式单测，并注意：首块从 `bom_len` 起但 **BOM 行首字节仍属于行内容**（`raw_lines` 与 `chunk_iter` 一致保留，供 `^\u{feff}` 等匹配）；UTF-16 使用编码对应的 `line_break`（`source.index.line_break`）与 `find_break` 处理双字节换行；CRLF 行尾 CR 由 `decode_cow` 的 `line_content_bytes` 去除；`chunk_iter` 对每个块从 `range.line_start` 起算行号，末尾无换行行与跨块超长行归属同一块不拆分、不重复。`total_lines` 严格沿用 `source.line_count().max(1)`；最终结果仍用现有 `tasks.into_iter().enumerate().map(...).collect::<BTreeMap>()` 顺序（重复图层 id 时后者覆盖前者，与单线程完全一致）；实现中不要额外用 `range.line_end` 截断行迭代（已由块字节范围保证 `line_end - line_start` 行），避免误丢末尾无换行行。

### 2. 协作式取消 API 与检查点

- 在 `loglayer-core::stats` 新增可取消入口（名称在实现时保持最小表面，例如 `compute_layer_stats_with_cancel(source, layers, search, cancel: Option<&CancelToken>) -> Result<BTreeMap<String, LayerStats>, CoreError>`）；保留现有 `compute_layer_stats(...) -> BTreeMap<String, LayerStats>` 作为不传令牌的兼容包装（行为不变，无错误返回）。
- 取消检查点：
  - `tasks.is_empty()` 之外，进入 `parallel::install` 前检查一次；
  - 每个分块闭包入口检查一次（覆盖已取消后新调度到的块）；
  - 块内逐行循环每 `1024` 行（或每行计数哈希/计数器到达间隔）调用 `token.check()?`，并对 `CancelToken::is_cancelled()` 做廉价判断；对超大单行/极端块也能在固定行数后退出；
  - `try_reduce` 后、构造最终 `BTreeMap` 前再检查一次，避免取消发生在最后一块结束瞬间时返回成功结果。
- 任一块返回 `Err(Cancelled)` 时整个计算返回 `Err(Cancelled)`，不返回部分 `BTreeMap`；`try_reduce` 的短路错误直接上抛。`CancelToken` 是粘性的 `Arc<AtomicBool>`，克隆共享同一标志；使用 relaxed/SeqCst 语义由现有 `CancelToken` 实现提供（`is_cancelled` 为 Relaxed 读，`check` 返回 `CoreError::Cancelled`）。

### 3. 宿主 `spawn_stats_job` 取消旧任务、完整生命周期清理与原子发布栅栏

**3.1 会话字段与构造路径**

- 在 `Session`（`crates/loglayer-local/src/state.rs:136`）新增 `pub stats_cancel: Option<CancelToken>`，与 `stats_seq` 同在会话 `Mutex<Session>` 锁保护下；不修改协议快照/持久化字段。
- 代码核对：生产路径中 `Session { ... }` 仅有一处字面量构造——`state.rs:1805`（`Session::open_with_progress`，`Session::open` 委托它）；`watch.rs:327` 的测试辅助与 `display_view.rs`/`export_view.rs`/`host.rs`/`watch.rs` 生产代码均通过 `Session::open*` 创建，无其它字面量/复制路径需要补字段；实现时在 `state.rs:1841` 附近初始化 `stats_cancel: None`（`stats_seq: 0` 旁）。`Session` 不实现 `Clone`，无需处理克隆丢失令牌。

**3.2 取消令牌全生命周期覆盖（具体位置与改法）**

| 路径 | 代码位置 | 改法 |
|:-----|:---------|:-----|
| 新统计触发（视图/搜索/装饰层/编码/监视刷新/ApplyView） | `host.rs:795` `spawn_stats_job` | 在会话锁内：现有 `source_baseline_state()` Stale 检查（若 Stale 内部会取消旧令牌并返回）→ 若 `session.stats_cancel.take()` 有旧令牌则 `cancel()` → `stats_seq += 1` → 创建新 `CancelToken` 存入 `stats_cancel` 并克隆给任务。递增 seq 与替换令牌同一临界区完成。 |
| 关闭/移除文件 | `host.rs:3526` `take_session_cancel` | 移除会话后锁定 session：除既有 `active_cancel`/`watch_cancel` 外，新增 `session.stats_seq += 1; if let Some(token)=session.stats_cancel.take(){ token.cancel(); }`；保证 CloseFile 后旧统计任务在检查点退出且发布前 `ptr_eq`/会话不存在双重拒绝。 |
| 替换旧会话 | `host.rs:3501` `cancel_session_jobs`（`CommitOpen` 在 `host.rs:492-494` 调用） | 在会话锁内新增 `session.stats_seq += 1; if let Some(token)=session.stats_cancel.take(){ token.cancel(); }`，与既有 `job_seq`/`watch_job_seq` 取消一致。 |
| 源基线变 Stale | `state.rs:418` `source_baseline_state(&mut self)` | 该方法最终返回 `Stale` 前执行 `if let Some(token)=self.stats_cancel.take(){ token.cancel(); }` 并返回 `Stale`。它是全部 4 个调用点（`host.rs:804`、`host.rs:833`、`state.rs:204` `ensure_source_baseline_for_read`、`state.rs:967` `file_snapshot`）的统一定义点，因此即使源变 Stale 后**没有**再触发新统计，下一次任意读取/快照/热路径检查发现 Stale 即取消进行中的统计任务，而非只等发布前检查。`spawn_stats_job` 自身入口发现 Stale 时也会取消旧令牌并直接返回。 |
| 计算完成发布前 | `host.rs:832-851` | 锁内最终栅栏（见 3.3）；Stale 调用同样会取消并取走令牌；令牌已取消则丢弃。 |
| 测试/其它 | `state.rs` 单测构造 | 新增字段仅在 `Session::open_with_progress` 字面量初始化，测试通过 `Session::open` 不需改字段；无 `Default`/`Clone` 隐式构造遗漏。 |

**3.3 发布竞态修复：最终检查与 `emit_rpc_event` 在会话锁内原子完成**

- 现状问题：`host.rs:826-850` 在会话锁内检查 `stats_seq`/Stale 后**释放锁**，再构建 DTO 并调用 `state_for_job.emit_rpc_event(...)`；新 `spawn_stats_job` 可在“释放锁 → emit”之间拿到会话锁递增 `stats_seq`、安装并取消令牌，随后旧任务仍把旧 `StatsFinished` 发出，违反“过期任务不得发布”。
- 代码核对：`AppState::emit_rpc_event`（`state.rs:953-962`）只做 `event_sequence.fetch_add(Ordering::SeqCst)`、原子读取 `workspace_revision()` 与 `rpc_events.send(ev.clone())`；`tokio::sync::broadcast::Sender::send` 为同步、有界非阻塞发送（无接收者也会立即返回 Err 被忽略），不获取任何会话锁、不 await、不阻塞。因此在持有 `current_arc.lock()` 时调用它不会死锁/长时间持锁。
- 新收尾顺序（必须在同一个会话锁守卫生命周期内）：
  1. `state.get_session(&file_id)` 存在且 `Arc::ptr_eq(&current_arc, &session_arc)`（否则返回，不触碰令牌）。
  2. 锁定 `current_arc`，**先检查 `stats_seq` 栅栏**：若 `session.stats_seq != stats_seq` 直接返回（旧结果被丢弃；不清理 `stats_cancel`，避免误清后来者令牌）。
  3. 再调用 `session.source_baseline_state()`：若 `Stale`（方法内部已取消并清空令牌）直接返回；`SafeAppend`/`Current` 继续。
  4. 再检查取消令牌：`token.is_cancelled()` 为真则直接返回（不发布；锁内 `stats_seq` 仍匹配时可安全清空本次 `stats_cancel`）。
  5. 构造 `LayerStatsDto` 映射，并在**仍持有该会话锁时**调用 `state_for_job.emit_rpc_event(RpcEventKind::StatsFinished { file_id, stats })` 完成事件发送。
  6. 仍在锁内将 `session.stats_cancel = None`（仅当 seq 匹配路径；因为新 `spawn_stats_job` 安装新令牌前必须先取得同一会话锁并递增 `stats_seq`，不存在并发安装的新令牌被误清；无需给 `CancelToken` 增加 `PartialEq`）。随后释放锁。
- 先后关系明确为：**指针/会话存在 → `stats_seq` → 源基线 Stale（可能取消令牌）→ 令牌未取消 → 持锁 emit → 清空本次令牌**。新提交与旧发布通过同一会话锁串行化：若新提交先获锁，旧任务随后看到 `stats_seq` 不匹配而丢弃；若旧任务先获锁且 seq 仍匹配，事件在锁内发出先于新提交（新提交尚未递增 seq/提交新视图），不存在“新视图提交后仍发旧事件”。事件发送本身极短，不改变正常 `StatsFinished` 时机语义。
- 关闭/替换路径同样与发布锁串行：移除会话或替换时先取得/移除 session 并取消令牌；旧任务若已进入发布锁则其事件属于关闭/替换前已提交视图，否则会话不存在/`ptr_eq` 失败/seq 不匹配而被拒。

**3.4 取消后不发布与事件语义**

- `join` 失败或计算返回 `Err(Cancelled)` 直接返回，不发布事件（与现有失败/过期一样静默）。
- 双重防线原因：取消令牌使旧任务尽早停止释放 CPU/线程；锁内 `stats_seq` + 会话身份 + 源基线 + 令牌检查保证即使取消置位与计算完成竞争也不发布过期结果。正常单次视图仍是“最新统计完成后异步发布一次”；快速切换时旧任务本来就被 `stats_seq` 丢弃，因此对外仍只看到最新一次 `StatsFinished`（基线实测已验证）。监控刷新/编码/视图/装饰层触发点保持现有调用位置，不新增/删除触发。

### 4. worker 上限与线程池复用

- 直接使用 `crate::parallel::install` 包裹 Rayon `par_iter`，从而沿用 `configure_worker_limit(1..=32)` 配置的受控引擎线程池；不新建 `ThreadPool`、不直接调用 `rayon::spawn`/全局 `par_iter` 绕过池；宿主调用位于 Tokio `spawn_blocking` 线程（非引擎池 worker），不会发生“池内 worker 阻塞等待同池任务”的嵌套死锁（与既有 `layers.rs`/`search.rs` 用法一致）。
- `worker=1` 时 Rayon 池只有 1 线程，块按顺序执行，退化为单线程扫描；仍保持相同结果与取消语义。动态切换 `configure_worker_limit` 时，`parallel::install` 在调用时读取当前 `POOL` 快照，已运行任务用旧池正常结束，后续任务使用新池；每次统计的累加状态完全局部，不共享可变全局状态。
- 多个并发统计任务各自在自己的 `spawn_blocking` 中进入同一受控池排队/并行，总并发受 worker 上限约束；结合旧任务取消，快速切换时不会堆积 N 个全量扫描。

### 5. 语义保持策略：保持解码文本匹配，不做未经证明的字节快路径

- 现有 `compute_layer_stats` 明确以 `source.decode_cow(bytes)` + `LineMatcher::matches_text` 为准（含 CRLF 行尾 CR 去除、行首 BOM、多编码解码与锚定正则）。改造只改变“在哪里累加”，不改变“怎么匹配”：
  - 继续逐行调用 `source.decode_cow(bytes)` 与全部 matcher 的 `matches_text`，不换用 `matches_bytes_with_encoding`、不跳过解码、不重排 matcher；
  - `stats_matcher_for`、level 默认列表、`LineMatcher::compile` 参数（`regex/caseSensitive/wholeWord`，忽略 `invert`）与 search matcher 编译完全复用；
  - 父过滤链（按图层顺序，只有启用 FILTER/LEVEL 加入 `active_filters`，渲染层不加入）与 task 顺序保持原实现。
- 因此并行结果只需通过“同一逻辑按块累加整数”保证等价；`decode_cow` 对 UTF-8 行通常是借用零拷贝，真正耗时在逐行匹配，保留文本语义风险最低。

### 6. 替代方案对比

| 方案 | 描述 | 收益/问题 | 结论 |
|:-----|:-----|:----------|:-----|
| A. 块并行 + 取消令牌 + 宿主栅栏（选定） | 复用 `chunk_ranges_from(0)` + `parallel::install`；新触发取消旧任务；保留 seq/身份/基线栅栏 | 1.3GB 三场景单线程 2.8–4.9s；块并行利用多核，取消消除旧任务堆积（基线 4 次 CPU 13.04s）；语义与内存边界清晰 | **采用** |
| B. 仅加取消/栅栏，不并行 | 旧任务检查点退出，但单次最新统计仍单线程 2.8–4.9s | 解决堆积但用户等待统计延迟不变；无法提升默认体验 | 不单独采用（与 A 合并） |
| C. 仅优化 matcher/解码（复用正则、字节匹配、跳过 decode） | 可能减少每行开销 | UTF-8 `decode_cow` 已零拷贝；主要开销是每行 regex；收益上限有限；换字节路径在 CRLF/BOM/锚定/整词/非 UTF-8 上存在语义漂移风险且需大量对拍 | 不作为本轮主线；若未来基准显示 regex 是瓶颈再单独立项对拍验证 |
| D. 字节快速路径 + 文本语义等价 | `matches_bytes_with_encoding`/bytes regex 直接匹配原始字节 | UTF-8 可省 decode（实际已是 Cow::Borrowed），但 `matches_text` 的 `strip_suffix('\r')`/BOM/wholeWord/锚定/多编码规则与 bytes 路径需逐项证明等价；统计现有语义是解码文本，改动风险高 | 否决（至少本轮不做） |
| E. 复用搜索结果/PlanResult/缓存统计 | 从已有 bitmap/plan 推导 count/分布或按（源版本+图层+搜索）缓存 | FILTER/LEVEL/search 或可从 plan 推导，但渲染层（HIGHLIGHT/ROWTINT）统计与父过滤任务、TRANSFORM 有序管线、cutoff/版本/缓存失效复杂；仍无法覆盖全部统计键；缓存命中场景有限且不解决新视图全量扫描 | 否决（复杂度大于收益，保持单一路径语义） |
| F. 仅最新任务队列/防抖（不取消运行中任务） | 合并中间触发或只保留最新 pending | 正在跑的旧任务仍跑完整个文件阻塞最新任务/占用 CPU；用户快速切换仍等旧任务资源 | 否决（必须取消运行中扫描） |
| G. 按 matcher 并行 | 每个 matcher 一个并行任务 | 每行需解码多次或共享同步；matcher 数量通常少于 worker；小图层配置不扩展 | 否决（块并行更优） |

### 7. 正确性、内存与取消语义细节

- **桶与行号**：`chunk_ranges_from(0)` 首块 `line_start=0`（`bytes` 从 `bom_len` 起），后续块 `line_start` 为下一块首行号；`line_end` 为独占末行号；`chunk_iter(range.bytes, range.line_start, lb)` 产出 `(global_line_index, &[u8])` 与 `source.raw_lines()` 的 `(line_index, bytes)` 一一对应（空/仅 BOM 源无块，count=0，分布 `[0.0;20]`）。分块只影响累加位置，不改变 `line_index` 或 `total_lines`。溢出安全：行号 `u64` 乘 20 前转 `u128`（与现有实现一致），`u64` 计数在 20 桶累加不回绕到实际规模。
- **浮点归一化**：桶计数全部用 `u64` 整数归并；仅最后按 `max_bucket` 做一次 `f64` 除法，顺序与单线程完全相同，避免分块浮点累加误差。
- **匹配/任务顺序**：保持 `matchers` 与 `tasks` 构建顺序及每行 `matched` 计算顺序；父过滤按 `task.parents.iter().all(...)` 判定；任务 id 作为 `BTreeMap` 键，最终必须保留现有 `tasks.into_iter().enumerate().map(...).collect()` 收集语义（重复图层 id 时按 tasks 顺序后者覆盖前者，单线程与并行完全一致；不改为 `entry().or_insert()` 等改变覆盖顺序的写法）。`total_lines` 严格为 `source.line_count().max(1) as u128`（与现有实现一致，空源为 1）。
- **内存**：每线程复用 `matched: Vec<bool>`（长度 = matcher 数）与固定 `counts/buckets` 累加器；块结果仅 `tasks.len() * (1 + 20) * 8` 字节量级。若用 `try_fold`/`try_reduce` 归并，峰值与活动 Rayon 分割/worker 数 × task 数 × 20 相关；不复制文件字节、不按行保存解码字符串或匹配行号。`chunk_ranges_from(0)` 的块元数据本身 O(块数)（约 1MiB/块，1.3GB ≈ 1251 项），与现有搜索/图层扫描一致。
- **取消**：令牌在每个块入口和每 1024 行检查；已取消则块立即返回 `Err(Cancelled)`；`try_reduce` 错误上抛；最终结果构建前再检查。取消是粘性的，重复检查无副作用。宿主的旧任务在 `spawn_blocking` 中看到取消后释放局部状态返回，最多只有一个最新有效任务在完整扫描。
- **host 边界**：新任务安装令牌/递增 `stats_seq` 必须在同一 session 锁内；旧任务发布前同时检查 `Arc::ptr_eq`、`stats_seq`、`SourceBaselineState` 与令牌未取消；发布成功后仅在 `stats_cancel` 仍等于本次令牌时清空。`CancelToken` 是 `Clone`（共享 Arc）可直接放入 session；`Session` 其他字段/序列化不变化。

### 8. 确定性测试钩子（`#[cfg(test)]`，零 release 开销）

- **核心 `crates/loglayer-core/src/stats.rs` 内部钩子**：在 `stats.rs` 内新增 `#[cfg(test)] mod test_hook`（参考 `compressed.rs` 既有 `#[cfg(test)] mod test_hook` 模式；不改 `compressed.rs`），生产代码中调用点全部用 `#[cfg(test)] test_hook::on_line(&source.path, line_index)` / `#[cfg(test)] test_hook::on_chunk(&source.path, chunk_index)` 包裹，release 编译时完全不存在钩子代码/原子读，不影响热路径性能。
  - 最小表面：`HookGuard`（静态互斥串行化钩子测试，Drop 复位状态避免影响其它测试）、按源路径 `path == ACTIVE_PATH` 隔离（仅匹配当前测试源，不干扰并行运行的其他 stats 单测）、`lines_scanned()`/`chunks_scanned()` 计数、可选暂停点（到达指定行/块时通过 `mpsc`/`Barrier` 通知测试线程并等待释放信号）。全部为 `cfg(test)` 模块内 `pub(crate)`/私有项，不新增公共 API、不改变 `compute_layer_stats` 签名。
  - 扫描中取消测试：worker=1 下在块内第 N 行暂停；测试线程收到“已到达”通知后调用 `token.cancel()` 并释放；断言返回 `Err(CoreError::Cancelled)`、无部分 `BTreeMap`、`lines_scanned() <= N + 1024` 且严格小于总行数（证明未完整扫描）；多 worker 场景断言返回 `Err(Cancelled)` 且取消后新调度块不再扫描完整数据。所有断言基于计数/通道，不写耗时阈值、不依赖 sleep。
- **宿主 `crates/loglayer-local/src/host.rs` 内部钩子**：`#[cfg(test)] mod stats_test_hook`（按 `file_id` 隔离、`HookGuard` 串行与复位），可在统计任务计算完成 `Ok` 后、取得最终发布会话锁之前暂停并通知测试线程；同样可提供“统计任务已安装令牌/开始计算”通知用于 Stale/关闭测试。仅测试编译，生产路径无开销。
  - 发布竞态确定性测试：旧任务 A（查询 `old`）计算完成并停在发布前钩子；测试线程触发新 `apply_view` B（提交新图层，递增 `stats_seq` 并取消 A 令牌），再释放 A；断言事件流中不出现 A 的 `StatsFinished`，仅最终出现 B 的事件且 payload 与单独执行 B 一致。
  - 快速切换/关闭/Stale 测试：用钩子暂停任务后分别执行连续切换、`CloseFile`、替换会话、文件截断/改写使 `source_baseline_state()` 返 Stale（触发任意读路径如 `GetFileInfo` 即可，无需新统计提交），断言令牌被取消、任务返回 `Cancelled`、无过期 `StatsFinished`。不使用 sleep/大文件碰运气式时序假设。

## Risks / Trade-offs

- [分块/行边界语义漂移（BOM、UTF-16 多字节换行、CRLF、末尾无换行、超长行、空文件）] → 复用 `source.chunk_ranges_from(0)`/`SourceFile::chunk_iter` + `decode_cow` 现有实现，不改行切分；新增对拍单测覆盖多编码、BOM、CRLF、超长行、空/仅 BOM、无尾换行，逐字段对比并行/串行与既有基线。
- [20 桶浮点/整数归并顺序差异] → 块内只累计整数 `u64`，归并只做整数相加，最后一次性归一化；测试覆盖首行/末行/桶边界/恰好总行数/空源/全无匹配/最大桶归一化。
- [取消后仍发布过期结果或竞态] → 令牌检查 + 会话身份 + `stats_seq` + 源基线四重条件；新令牌在锁内安装，最终检查与 `emit_rpc_event` 在**同一会话锁内**完成，消除释放锁到 emit 的窗口；测试用 `#[cfg(test)]` 发布前暂停钩子确定性验证旧结果完成收尾与新提交/关闭/Stale 竞争不发布过期事件。
- [取消检查导致正常扫描性能回退] → 每 1024 行一次原子读（相对逐行 regex 可忽略），块入口一次；性能验收记录 worker=1 单块/多块 fixture 与同轮基线对比，要求中位数变化在噪声范围内（≤10%）；若回退则根据实测调整间隔（如 4096 行）或检查策略，仍保证有限检查点并记录数据。
- [池死锁/超出 worker 上限] → 统计入口仅经 `parallel::install` 使用已配置池；宿主调用位于 Tokio blocking 线程而非引擎池 worker；不嵌套 `install`/不新建线程池；测试覆盖 worker=1/4/16 等价与切换；不调用 `rayon` 全局池直接并行。
- [多任务内存/线程堆积] → 取消旧令牌 + 每块/检查点退出；累加器固定大小，不保存行内容；快速切换验收对比宿主 CPU 与单次基线。
- [小文件/单块开销] → `tasks.is_empty()` 直接返回空 `BTreeMap`（不调用 `parallel::install`）；单块仅一次 `install`/Rayon 调度；验收用小 fixture（如 256KB 单块与 4MB 多块）多轮预热后取中位数/平均，对比 worker=1 与同轮单线程基线允许噪声（中位数 ≤10% 退化），不写脆弱绝对耗时单测。
- [重复图层 id 与 BTreeMap 行为] → 保留现有 `tasks.into_iter().enumerate().map(...).collect()` 插入语义；新增测试覆盖重复 id 与禁用/空 id（若既有行为为后者覆盖则保持一致，不顺手改变）。
- [工作区既有未提交改动冲突] → 只改本轮涉及的 `stats.rs`/`host.rs`/`state.rs`/相关测试与文档，不格式化/覆盖第 1 轮 `source.rs`/`compressed.rs`/`parallel.rs`/`host.rs` 既有改动（修改时最小局部 diff），不动 `access.rs`/`rpc.rs`；不提交大文件/临时脚本，Phase 1 临时 benchmark 结束前清理。

## Adversarial Review（先假设方案是错的）

| 攻击点 | 质疑 | 应对/证据 |
|:-------|:-----|:----------|
| `raw_lines()` 与 `chunk_ranges_from(0)/chunk_iter` 不完全等价 | BOM 偏移/UTF-16 双字节换行/CRLF/空文件/仅 BOM 可能行号或内容不同，导致统计漂移 | 直接复用 `LineIndex` 同一 `checkpoints` + `find_break`/`chunk_iter`；对拍测试覆盖 UTF-8/GBK/UTF-16 LE/BE、CRLF/LF、BOM、空/仅 BOM、无尾换行、超长行；逐字段比较并行/串行（含 tasks/id/20 桶）；若发现差异必须在实现前修复分块逻辑而非放宽测试 |
| 桶边界/浮点误差 | 分块后 `line_index * 20 / total_lines` 或浮点归一化顺序不同导致分布差 1 ulp | 公式逐字保留 `u128` 整数除法 `.min(19)`；块内和归并仅 `u64` 整数；最后单次归一化；测试首行/桶边界/末行/空源/最大桶为 1 与 0 的分布精确值 |
| 取消不生效/仍跑完 | 只在块边界检查，1.3GB 单块/大块可能延迟；或取消后最后一块仍提交 | 块入口 + 每 1024 行 + 计算前/最终返回前检查；`try_reduce` 错误上抛不返回部分；取消检查原子 Relaxed 读开销极低；核心用 `#[cfg(test)]` 行/块暂停钩子+通道在指定行取消，断言 `Cancelled`、无部分结果、扫描行数/块数有界；宿主用发布前暂停钩子确定性断言快速切换仅最后 1 个 `StatsFinished` |
| 取消后仍发布旧结果（竞态） | 新视图提交与旧任务完成收尾同时发生，甚至卡在“释放锁 → emit”窗口；旧任务在取消前已完成计算 | 最终检查与 `emit_rpc_event` 在同一会话锁内完成（emit 仅原子 + broadcast send，不取会话锁/不阻塞）；先查 `stats_seq` 再 Stale/令牌；新提交必须在同一锁内递增 seq；用 `#[cfg(test)]` 发布前暂停钩子+通道屏障确定性验证提交后不发旧事件 |
| worker 上限被绕过 | 直接 `par_iter` 走 Rayon 全局池或新建池，导致超出 `configure_worker_limit` 或嵌套死锁 | 只用 `parallel::install` 包 `par_iter`，不直接调用 rayon 全局并行；宿主在 `spawn_blocking`；测试 `configure_worker_limit(1/4/16)` 结果等价与切换安全；不提供额外线程池 |
| 内存随行数增长 | 每行存储 `Cow`/匹配结果/行号导致 22M 行 OOM | 每行仅临时 decode 并更新固定 `[u64;20]`；块归并只传累加器；没有 `Vec` 按行 push；测试/基准观察峰值内存并检查实现不收集行；取消中任务局部状态释放 |
| 性能收益不足或回归 | 分块调度/取消检查/多任务竞争导致比单线程慢；小文件变慢 | Phase 2 用同一 1.3GB fixture 复测三场景 worker=1/4/16；目标 worker=4 相对基线 ≥2×（HIGHLIGHT 2.96s、FILTER+LEVEL+search 4.87s、无匹配 2.83s）；另测 256KB 单块与 4MB fixture 的 worker=1 相对同轮基线中位数 ≤10% 噪声；4 次快速切换对比同轮单次最新视图宿主 CPU 基线；单测不做脆弱绝对耗时断言，依赖对拍/事件/取消断言与基准记录 |
| 无任务/短路路径被取消误伤 | 无图层时传已取消令牌是否应返回空还是 Cancelled 语义不一致 | 明确 `tasks.is_empty()` 直接返回空 `BTreeMap` 且不扫描（与既有语义一致）；取消测试只针对有任务场景；spec 场景已固定 |
| 事件时机/协议变化 | 并行完成更快导致事件提前、或取消旧任务减少事件被前端依赖 | 事件仍在最新统计完成时异步发布一次；快速切换前旧任务结果本被 `stats_seq` 丢弃（基线实测仅 1 条），不改变可见事件集合/字段；协议/生成类型/前端零改动，`protocol:check` 验证 |
| 与第 1 轮未提交改动冲突 | 修改 `host.rs`/`source.rs` 可能覆盖工作区已有优化 | 本轮只做 `stats.rs` 新逻辑、`host.rs` `spawn_stats_job`/`cancel_session_jobs`/`take_session_cancel` 最小局部修改、`state.rs` 字段/初始化/`source_baseline_state` 清理；不重写/格式化 `source.rs`/`compressed.rs`/`parallel.rs`/`docs/BENCHMARKS.md` 既有改动；Phase 1 不改生产代码、不 commit |

## 性能验收口径（Phase 2 实现后复测）

- **固定环境与 fixture**：同一 WSL/Linux 机器、`/tmp/opencode/large_test.log`（1.3GB / 22,919,353 行），release 构建，记录 CPU/内存/rustc 版本与命令；三场景与 Phase 1 基线一致：HIGHLIGHT `ERROR`、FILTER `ERROR` + LEVEL(ERROR,WARN) + HIGHLIGHT `Database` + search `connection`、全无匹配 `ZZZ_NO_SUCH_TOKEN_9F3A`。
- **正确性口径**：并行（worker=4、16）与串行（worker=1）结果逐字段一致（与 Phase 1 基线 counts/分布对比）；所有既有 stats/layer 单测 + 新增对拍/取消/事件单测通过；`npm run protocol:check` 无漂移。
- **大文件性能口径**：预热后每项多轮（如 3 轮）取平均/中位数并记录每次原始值；记录 worker=1/4/16 三场景耗时、吞吐及加速比，目标 worker=4 相对 Phase 1 单线程基线 ≥2×（并记录实际值）。
- **小文件/单块回归口径**：新增小 fixture——256KB 单块文件与 4MB 多块文件（同三场景简化查询），预热后各跑 ≥5 轮取中位数（同时记录均值与波动范围）；要求 worker=1 相对**同机同轮**改造前/单线程基线路径（同 fixture、同页缓存状态）中位数回退不超过 10%（允许测量噪声，超过则调取消检查间隔或优化调度并复测）；`tasks.is_empty()` 不调用 `parallel::install` 由单测/代码断言确认。不把耗时阈值写成单测断言。
- **取消/堆积口径**：CPU 采集限定为宿主进程范围：Linux `/proc/<pid>/stat` 的 `utime + stime` 字段按 `USER_HZ`（通常 100，10ms tick）换算为毫秒；同一机器同一轮先测“单次最新视图”基线（一次 `apply_view` + 其统计完成，含 plan 计算）重复 3 次取中位数，再测连续快速 4 次 `apply_view`（等最后一次 `StatsFinished` 后立即结束采样），比较 burst 总 CPU / 同轮单次基线 CPU（目标 ≤1.5×，并同时记录 4 次 `apply_view` 自身 plan CPU 作为拆分参考）；断言只用于基准记录，不作为单测硬阈值。事件侧必须记录：整个 burst 后仅 1 条最终 `StatsFinished`，且其 payload 与单独执行最后视图逐字段相等；旧任务不完整跑完（可由核心/宿主钩子单测额外确定性验证）。不提交临时 benchmark/fixture。
- **文档记录**：最终原始数字追加到 `docs/BENCHMARKS.md` 新章节（最小 append，不覆盖/重排第 1 轮未提交内容）或 `design.md`；临时脚本/大文件不入库。

## Migration Plan

无数据/协议迁移。Phase 2 先写红测（并行/串行多编码/桶边界对拍、预取消/扫描中取消、宿主快速切换仅发布最新/关闭替换竞争、worker 上限等价、事件载荷/既有语义），确认失败后实现 `stats.rs` 并行+取消与 `host.rs`/`state.rs` 令牌接线，转绿后按上述口径复测并记录；回滚仅需还原这几个文件的改动（无持久化/协议/配置变化）。不升版本号、不发布、不归档。

## Open Questions

- 可取消 API 的最终命名与是否把 `CancelToken` 设为 `Option<&CancelToken>`（与 `layers.rs`/`search.rs` 现有签名风格一致）或独立取消包装；保持 `compute_layer_stats` 既有签名不变以最小化调用方改动。
- 分块归并用 `try_fold/try_reduce`（内存最小、错误短路）还是 `map().collect()` 后归并（更简单但 1.3GB 约 1251 份累加器）；实现时优先 `try_fold/try_reduce` 并确认性能/可读性。
- 若后续基准显示每 1024 行取消检查或小块调度对 worker=1 有小幅回退，可将检查间隔调大（仍满足“有限检查点”要求），但需先以数据决定而不提前复杂化。

## Why

图层统计（`statsFinished`）当前在每次打开/视图/搜索/装饰层/编码/监视刷新提交后，通过 `spawn_stats_job` 异步启动 `loglayer_core::stats::compute_layer_stats`，对整份源文件做一次单线程全量逐行解码与匹配扫描；快速切换图层或搜索时旧任务不会被取消，只靠 `stats_seq` 在完成后丢弃结果，多个整文件扫描并发堆积占用 CPU 与执行线程池。1.3GB / 22,919,353 行真实日志基线：单次 HIGHLIGHT 查询 `ERROR` 约 2.96s（422 MB/s），FILTER+LEVEL+HIGHLIGHT+search 约 4.87s（257 MB/s），全无匹配约 2.83s（441 MB/s）；宿主连续 4 次 `apply_view` 期间统计只发布最后 1 次，但宿主 CPU 消耗约 13.04s（单次基线 3.01s 的 4.3 倍），证明 3 个过期任务仍完整跑完。需要在保持 `StatsFinished` 结果与事件语义完全不变的前提下，并行化扫描并让过期/取消任务在检查点提前退出。

## What Changes

- 将 `compute_layer_stats` 的单线程整文件扫描改为按 `SourceFile` 稀疏块（`chunk_ranges_from(0)`）分块的受控并行扫描，复用 `loglayer_core::parallel::install` 与现有 worker 上限（`configure_worker_limit`，1..=32），按块归并计数与 20 桶分布；单 worker 退化为顺序扫描。
- 为统计计算增加协作式取消入口（基于 `CancelToken`）：在任务开始、块边界与固定行间隔检查取消，取消后返回 `Cancelled` 且不产生/发布部分结果；保留既有 `compute_layer_stats` 公共调用语义（不传取消令牌时行为不变）。
- 宿主 `spawn_stats_job` 为每个会话维护统计取消令牌并覆盖完整生命周期：视图/搜索/装饰层/编码/监视刷新提交再次触发统计时先取消上一个统计任务，再递增 `stats_seq` 启动新任务；`take_session_cancel`（关闭/移除）、`cancel_session_jobs`（替换旧会话）与 `source_baseline_state()` 返回 Stale 时同样取消令牌（源变 Stale 但未再触发新统计也能尽早退出）；完成后仅在持有会话锁且 `stats_seq` 仍匹配时清空本次令牌，避免清掉并发安装的新令牌。
- 发布 `StatsFinished` 的最终栅栏与事件发送在会话锁内原子完成（`emit_rpc_event` 仅原子计数 + 无锁 `broadcast::send`，不获取会话锁、不阻塞），消除“释放锁 → emit”窗口内新提交先递增 `stats_seq` 后旧事件仍发出的竞态；既有 `stats_seq` + 会话身份 + 源基线栅栏保留为最终发布防线。
- 测试策略采用 `#[cfg(test)]` 内部观测/暂停钩子实现确定性取消与发布竞态验证（仅测试编译、按源/文件隔离、不暴露公共 API、不影响 release 热路径），不使用 sleep/脆弱耗时断言。
- 保持统计语义与事件协议完全不变：图层 id 键、启用/禁用与父过滤（FILTER/LEVEL 作为父条件、渲染层不作为父条件）、LEVEL/查询/搜索匹配规则、源编码解码（含 GBK 等）、CRLF/行首 BOM/超长行、20 桶公式与归一化、空任务与搜索虚拟 id `search` 均逐字段一致；不改变 `StatsFinished` 事件时机语义（仍为最新有效视图完成时异步发布一次）、不改协议/生成类型/前端、不升版本号、不发布。
- 增加核心/宿主单测与可复现性能基线记录：并行与串行结果逐字段一致、取消/过期任务不发布且在检查点退出、确定性发布竞态、worker 上限与内存有界约束；必要时在 `docs/BENCHMARKS.md` 追加最小章节（不覆盖既有未提交改动），不提交大文件或临时脚本。
- 明确不在本轮范围：`get_log_level_stats` / `count_log_levels`（`layers.rs` 另一条单线程整文件 `raw_lines` + 正则 captures 扫描路径）不处理，后续单独评估。

## Capabilities

### New Capabilities

- `layer-stats-performance`: 定义图层统计计算的并行/串行语义等价、取消与过期任务语义、worker 上限与内存有界、以及 `statsFinished` 结果/协议不变等性能与正确性要求。

### Modified Capabilities

无。

## Impact

- 核心：`crates/loglayer-core/src/stats.rs`（分块并行、取消令牌、结果归并；必要时复用 `source.rs` 既有块迭代与 `parallel.rs` 线程池，不新增依赖）。
- 本地宿主：`crates/loglayer-local/src/host.rs`（`spawn_stats_job` 取消令牌、锁内发布栅栏、`cancel_session_jobs`/`take_session_cancel` 清理）与 `crates/loglayer-local/src/state.rs`（会话统计取消令牌字段、`Session::open_with_progress` 初始化、`source_baseline_state()` 返回 Stale 时取消取走令牌）。
- 测试：`crates/loglayer-core/src/stats.rs` 核心单测与内部 `#[cfg(test)]` 确定性钩子、`crates/loglayer-local/src/host.rs` 宿主事件/取消/发布竞态单测；性能基线以临时 benchmark/宿主脚本测量并清理，不提交大文件或临时文件。
- 协议/生成类型/前端/外部依赖无变化；不改 `access.rs`/`rpc.rs` 及其他既有未提交改动；不升版本号。

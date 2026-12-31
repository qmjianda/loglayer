# Tasks

## 1. 规格与基线（Phase 1，已完成）

- [x] 1.1 创建 OpenSpec 变更 `optimize-layer-stats-performance`，产出 `proposal.md`、`design.md`、`specs/layer-stats-performance/spec.md`、`tasks.md`。
- [x] 1.2 真实测量 1.3GB / 22,919,353 行日志的 `compute_layer_stats` 单线程基线：HIGHLIGHT `ERROR` 2961.3ms（422.3 MB/s，3,819,892 匹配）、FILTER+LEVEL+HIGHLIGHT+search 4869.3ms（256.8 MB/s）、全无匹配 2834.3ms（441.3 MB/s）；记录环境/命令/原始数字至 design.md。
- [x] 1.3 真实测量宿主 `spawn_stats_job`/快速切换证据：单次 `apply_view` 统计 3019.7ms（宿主 CPU 3010ms）；连续 4 次 `apply_view` 仅发布最后 1 条 `StatsFinished` 但宿主 CPU 13040ms（~4.3×）、尾部仍有 CPU 消耗，确认旧任务仍跑完整扫描。
- [x] 1.4 完成替代方案对比与对抗式复核（AC 场景、分块等价、桶公式、取消竞态、worker 上限、内存、事件协议、风险应对）并清理 Phase 1 临时 benchmark/fixture 脚本。
- [x] 1.5 Phase 1 约束检查：未实现生产/测试代码、未升版本、未发布、未归档、未改动第 1 轮未提交改动/`access.rs`/`rpc.rs`/其它 OpenSpec 变更。

## 2. ATDD 验收测试（红）

- [x] 2.1 核心对拍单测：构造覆盖 UTF-8/GBK/UTF-16 LE/BE、CRLF/LF、行首 BOM、空文件/仅 BOM、末尾无换行、超长行的内存源，断言分块并行实现（worker>1）与单线程基线/串行结果逐字段一致（键集合、`count`、20 项 `distribution` 精确相等）；覆盖首行/桶边界/末行/总行数 0 的 20 桶公式边界与归一化（含无匹配 `[0.0;20]`）。
- [x] 2.2 核心语义单测：覆盖父过滤（FILTER/LEVEL 受父条件且作为后续父条件；HIGHLIGHT/ROWTINT 不受后续影响）、仅启用层、禁用层、空 id/空查询/非法正则跳过、搜索虚拟键 `search` 与空搜索、无任务空 `BTreeMap`；覆盖重复图层 id 既有覆盖语义；实现前新增并行 API 测试在旧代码上编译失败/断言失败确认红灯（既有单线程语义测试保持通过作为基线）。
- [x] 2.3 核心确定性取消单测（基于 `#[cfg(test)] stats::test_hook`：静态互斥 guard + active source path 隔离 + 行/块计数 + 在指定行/块用 mpsc/Barrier 暂停/通知，release 不编译）：预取消 `CancelToken` 返回 `Err(CoreError::Cancelled)` 无部分结果；worker=1 在指定第 N 行暂停后取消，断言返回 `Cancelled`、`lines_scanned <= N + 1024` 且小于总行数、无完整扫描；多 worker 取消后不再扫描完整数据；无任务路径不误返回错误；不写耗时阈值/不依赖 sleep；实现前确认红灯。
- [x] 2.4 宿主确定性单测（基于 `#[cfg(test)] host::stats_test_hook`：按 file_id 隔离、计算完成后取得发布锁前暂停并通知，release 不编译）：保留既有 `stats_events_follow_applied_view_and_decorations`；用屏障让旧任务计算完成停在发布前，再触发新 `apply_view`（递增 seq/取消旧令牌）后释放旧任务，断言提交后不出现旧 `StatsFinished`、仅最终最新事件且 payload 等于单独执行最终视图；另覆盖快速连续切换、`CloseFile`（`take_session_cancel`）、`CommitOpen` 替换（`cancel_session_jobs`）、文件改写/截断令 `source_baseline_state()` 返回 Stale（仅经 `GetFileInfo` 等读路径触发、不新发统计）时令牌被取消/任务退出且不发布；不写耗时阈值/sleep；实现前确认红灯。
- [x] 2.5 线程池/内存单测：`configure_worker_limit(1)` 与多 worker 结果等价（worker=1 顺序、结果一致）；运行中切换 worker 无死锁/结果串扰；并发不同统计配置结果隔离；`tasks.is_empty()` 不触发 `parallel::install`（可经内部计数/代码断言）；检查实现不按行保存内容/结果（代码审查 + 内存增长基准记录），实现前确认红灯。
- [x] 2.6 性能基准脚本（临时，结束前清理）：复用/重建 1.3GB fixture 测量三场景 worker=1/4/16；新增 256KB 单块与 4MB 多块 fixture 测 worker=1 相对同轮基线中位数（≥5 轮预热，允许 ≤10% 噪声）；宿主用 `/proc/<pid>/stat` 采集进程 utime+stime 对比同轮单次最新视图与快速 4 次 `apply_view`（含 plan CPU 拆分），记录事件数/最终 payload/原始数字。

## 3. 核心实现

- [x] 3.1 `crates/loglayer-core/src/stats.rs`：新增可取消入口 `compute_layer_stats_with_cancel(source, layers, search, cancel: Option<&CancelToken>) -> Result<BTreeMap<String, LayerStats>, CoreError>`；保留 `compute_layer_stats` 兼容包装（不传令牌返回原类型，行为不变）；不改变 matcher/task/父过滤/搜索构建、`decode_cow` + `matches_text`、桶公式与归一化。
- [x] 3.2 `crates/loglayer-core/src/stats.rs`：按 `source.chunk_ranges_from(0)` + `SourceFile::chunk_iter(..., lb)` 在 `crate::parallel::install` 内使用 Rayon `try_fold/try_reduce` 分块扫描与整数归并；`tasks.is_empty()` 短路；块内复用 `matched: Vec<bool>` 与固定 `counts`/`buckets`；桶号严格 `((line_index as u128)*20 / total_lines.max(1)).min(19)`；仅最后归一化分布。
- [x] 3.3 `crates/loglayer-core/src/stats.rs`：在计算前、块入口、块内每 1024 行、最终结果构建前检查 `CancelToken`；取消返回 `Err(Cancelled)` 且不返回部分结果；确保 worker=1/多 worker 均无额外线程池/不绕过 `parallel::install`。
- [x] 3.4 `crates/loglayer-local/src/state.rs`：`Session` 新增 `stats_cancel: Option<CancelToken>`；仅在 `Session::open_with_progress` 的 `Session { ... }` 字面量（约 1805 行）初始化 `stats_cancel: None`（已确认无其它字面量/复制路径）；`source_baseline_state()`（约 418 行）返回 `Stale` 前取消并 `take()` 令牌，覆盖全部 4 个调用点（含未再触发新统计的 Stale 检测）；不修改快照/协议/持久化字段。
- [x] 3.5 `crates/loglayer-local/src/host.rs`：`spawn_stats_job` 在会话锁内取消旧 `stats_cancel`、递增 `stats_seq`、安装新令牌并克隆给计算；`spawn_blocking` 调用可取消入口；`Err(Cancelled)`/join 失败静默不发布；`Ok` 收尾按顺序在同一次会话锁守卫内完成：`Arc::ptr_eq` + 会话存在 → `stats_seq` → `source_baseline_state()`（Stale 返回）→ 令牌未取消 → 构造 DTO 并持锁调用 `emit_rpc_event`（已核对仅原子操作 + `broadcast::send`，不取会话锁/不阻塞）→ 仅在 seq 匹配路径清空 `session.stats_cancel = None`（无需 `PartialEq`，新令牌安装必须先取同锁并递增 seq），随后释放锁；`cancel_session_jobs`（约 3501 行）与 `take_session_cancel`（约 3526 行）取消并取走 `stats_cancel`（同时递增 `stats_seq`）；保持现有触发点与 `StatsFinished` 事件结构不变。
- [x] 3.6 新增仅 `#[cfg(test)]` 的内部钩子（`stats.rs::test_hook` 行/块计数与暂停通知、`host.rs::stats_test_hook` 发布前暂停通知；按源/文件隔离、Guard 复位、只测试编译、不影响 release 热路径、不暴露公共 API），并确保全部新增/既有核心与宿主测试转绿；按简洁原则检查函数职责/命名，不引入无关抽象。

## 4. 验证与文档

- [x] 4.1 运行 `cargo check --workspace`、`cargo test --workspace`、`npm run protocol:check` 全绿；确认未修改协议/前端、`get_log_level_stats`/`count_log_levels`（明确本轮 Non-Goal）、`access.rs`/`rpc.rs`、未新增依赖；检查 diff 未覆盖第 1 轮未提交改动、不 commit。
- [x] 4.2 按 design.md 性能验收口径复测 1.3GB 三场景 worker=1/4/16、256KB/4MB 小文件 worker=1 回归（≥5 轮中位数 ≤10% 噪声）与宿主快速 4 次 `apply_view`（`/proc/<pid>/stat` 进程 CPU 对比同轮单次最新视图基线、4 次 plan CPU 拆分、仅 1 条最终事件且 payload 等于最后视图）；若 worker=1 回退则调整取消检查间隔/策略并复测；最终原始数字追加到 `docs/BENCHMARKS.md` 新章节（最小 append，不覆盖第 1 轮未提交内容）或 `design.md`；清理临时 benchmark/脚本/fixture（不提交大文件）。
- [x] 4.3 勾选 tasks 并运行 `npx --no-install openspec-cn validate optimize-layer-stats-performance --strict` 通过；不升版本号、不发布、不归档。

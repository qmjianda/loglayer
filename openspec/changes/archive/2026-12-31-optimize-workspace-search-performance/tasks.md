# Tasks

## 1. 规格与基线（Phase 1，已完成）

- [x] 1.1 建立真实多文件基线：120 文件 / 174MB fixture，串行 376–392ms（open 阶段约 55%，raw_lines 匹配约 165–175ms；编码检测 2.5ms、LineIndex 14.7ms、其余主要为指纹 SHA-256），清理临时 fixture/benchmark 文件。
- [x] 1.2 早停机制原型测量：fixture1（120×1.45MB）+ fixture2（30 文件，第二文件早匹配），验证自适应首文件窗口 + FIFO worker 队列 + 共享 stop（每 64 行检查）：首文件 max=1/200 为 opened=1、行数同串行，耗时 0.19–1.14ms vs 串行 1.76–2.51ms；第二文件 max=1 为 20,138–23,146 行 vs 串行 20,010，耗时 1.87–2.71ms vs 4.73–5.01ms；全无匹配 27.8ms(w=16)/45.7ms(w=4) vs 串行 343–356ms；同时发现池外 `spawn/spawn_fifo` LIFO 问题，改自有 FIFO 队列解决。
- [x] 1.3 产出 proposal.md / design.md / specs/workspace-search/spec.md / tasks.md，包含替代方案、对抗式复核与可验收 WHEN/THEN 场景。

## 2. ATDD 验收测试（红）

- [x] 2.1 核心对拍单测：`scan_source_matches_source_file_across_encodings_and_bom_boundaries` 对比轻量 `ScanSource` 与 `SourceFile::open + raw_lines/decode_line`，覆盖空文件、仅 BOM（UTF-8/UTF-16 LE/BE）、BOM 长于或不足内容长度、UTF-16 BOM+内容、GBK/Windows-1252、LF/CRLF、末尾无换行、行首 BOM、行尾 CR；实现前编译失败确认红灯。
- [x] 2.2 宿主等价单测：`workspace_search_parallel_matches_serial_semantics_across_files_and_encodings` 在 worker=1 与 4 下逐字段对比（普通/CRLF/UTF-16/仅 BOM/空/行首 BOM/超长行/GBK/嵌套目录/有效与损坏 gzip），并保留空查询、非法正则、`max_results=0`、恰好上限、超限、2000 文件上限、白名单符号链接等既有测试；实现前新增行为测试在串行基线通过（等价护栏），新 API 测试红灯。
- [x] 2.3 早停单测：`workspace_search_first_file_early_stop_max1/max200_does_not_touch_later_files_or_gz` 断言只返回首文件、后续 `.gz` 不写解压缓存；`workspace_search_middle_file_early_stop_stops_before_later_gz` 断言第二文件截断只返回第二文件、后续 `.gz` 不解压；结果与串行一致。
- [x] 2.4 `.gz` 并发单测：`concurrent_same_source_prepare_decompresses_once`（只解压一次/串行 max_in_flight=1）、`concurrent_different_sources_prepare_in_parallel`（max_in_flight=2）、`concurrent_same_source_prepare_in_fallback_decompresses_once`（受管临时目录回退路径）、`concurrent_symlink_alias_prepare_reuses_same_cache_once`（规范化同源符号链接别名共享缓存）、弱引用锁表回收断言；既有损坏 gzip/缓存一致/安全回退测试回归；实现前编译失败确认红灯。
- [x] 2.5 线程池/并发/资源单测：`spawn_runs_task_on_configured_pool`、`worker=1` 等价与无死锁、`workspace_search_concurrent_requests_isolated_and_worker_switch_safe`（并发不同根/查询 + 运行中切换 worker 配置不串扰/不死锁）、`max_results=0`/存在性探测/2000 文件上限/Skipped 占位保持顺序由既有与等价测试覆盖；跨度暂存以行为断言（重复匹配、精确/超出上限）验证，未增加公共测试钩子；实现前 `spawn` 编译失败确认红灯。
- [x] 2.6 验收性能测量：临时 `/tmp/opencode` fixture（`normal` 120 文件 174MB、`mixed` 90 普通+30 `.gz` 134MB、`second` 30 文件 43MB）+ 临时 Node `/rpc` 驱动（同 `scripts/smoke.mjs` 协议）测宿主完整路径 worker=1/4/16，覆盖全无匹配、max=5000、早截断 max=1/200 首文件与第二文件、mixed 冷/热 gz；原始数字已记录到 `docs/BENCHMARKS.md`“工作区搜索性能优化（2026-12-31）”小节；临时 fixture/驱动已清理。

## 3. 实现

- [x] 3.1 `crates/loglayer-core/src/source.rs` 新增最小 `ScanSource`：mmap + 同 64KiB 采样 `resolve_encoding` + `encoding::bom_length(data, sp.id)`，`RawLineIter::from_scan` 复用 `find_break`/行推进与空/BOM 语义，`decode_line` 复用 `trim_line_cr`/`decode_bytes`；字段私有、无无关字段/公共测试钩子，不建 `LineIndex` 不算指纹。
- [x] 3.2 `crates/loglayer-core/src/parallel.rs` 新增 `spawn(f)`：读取当前配置池 `Arc<ThreadPool>` 异步投递（未配置回落 rayon 全局池），不阻塞调用线程；既有 `configure_worker_limit`/`install` 语义不变。
- [x] 3.3 `crates/loglayer-local/src/host.rs` 改 `search_workspace_impl`：`spawn_blocking` 线程做协调器（池外），FIFO mpsc 作业队列 + `current_worker_limit()` 常驻 worker 循环 + 自适应首文件窗口(1→W) + 共享 `AtomicBool stop`（每 64 行/64KiB 检查）+ 按索引重排/窗口在途+待归并上界 + 仅存跨度（每文件 ≤剩余+1，达上限即停）+ 内容只对入选结果生成 + 达到上限后存在性探测 + 截断后停止派发/丢弃/有界等待退出；`.gz` 按前缀提交门控优先派发、非 `.gz` 可并行；保持 root/空查询/正则编译顺序、错误映射、Skipped 占位顺序、`file_scan_truncated` 既有提前停止行为与 2000 文件上限。
- [x] 3.4 `crates/loglayer-core/src/compressed.rs`：抽取 `canonical_source_key` / `source_ids_with_key` 共享同一源身份键；弱引用锁表 `OnceLock<Mutex<HashMap<_, Weak<Mutex<()>>>>>`（获取时 retain 回收）；锁置于 `materialize_gzip_with_temp` 内覆盖 workspace/fallback 全流程且仅加锁一次无重入；修正硬链接不共享缓存的注释；测试专用计数/延迟 hook 仅在 `#[cfg(test)]` 且按测试根目录隔离。
- [x] 3.5 全部新增与既有测试转绿；按简洁原则抽取 `execute_workspace_search`/`scan_workspace_file` 职责分离，未引入无关抽象。

## 4. 验证与文档

- [x] 4.1 运行 `cargo check --workspace`、`cargo test --workspace`、`npm run protocol:check` 全部通过；`cargo fmt --check` 因仓库既有未格式化区域（如 `crates/loglayer-core/examples/native_bench.rs`、`anchor.rs`、`host.rs` 既有测试等）失败，本次新增/修改代码经逐文件 rustfmt 检查无 diff；未改前端无需前端检查。
- [x] 4.2 宿主完整路径性能已按固定口径复测并记录到 `docs/BENCHMARKS.md`（worker=1/4/16；normal 全无匹配 156.3/88.5/62.4ms；max=5000 24.8/15.8/17.7ms；早截断 max=1 0.60/0.57/1.00ms、max=200 1.48/1.50/1.89ms；第二文件 max=1 1.97/2.15/2.57ms；mixed 冷/热与 max=5000 原始数字）；临时 fixture/驱动已清理，单测无绝对耗时断言。
- [x] 4.3 勾选任务并运行 `npx --no-install openspec-cn validate optimize-workspace-search-performance --strict` 通过；不升版本号、不发布、未归档。

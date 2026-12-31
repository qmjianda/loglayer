# Tasks

## 1. 规格与基线（Phase 1，已完成）

- [x] 1.1 确认热点与调用链：`layers.rs:1078-1093` 循环 `compile_condition`（`484` 调用 `source.latest_timestamp()`），位于 `layers.rs:1143` 的 `parallel::install` 之前、宿主 `apply_view` 的 `spawn_blocking` 中；`plan.rs:126-153` 调用顺序已核对；`parallel.rs:45-55` 的 `install` 与 Rayon `in_worker` 同池内联源码已核对；`open_incremental`（`source.rs:1094-1161`）/`cutoff_view:938`/`reindex_with_encoding:998`/`from_memory:909`/`open:872`/`open_validated:768` 的缓存语义已逐处读取确认。
- [x] 1.2 真实基线：`/tmp/opencode/large_test.log`（1.3GB / 22,919,353 行 / UTF-8，页缓存热）；`latest_timestamp()` 冷 2967.8 / 3311.8 / 3291.6 / 3323.8ms，缓存 0.0001ms，结果 `Some(2026-01-29T20:52:59)`；同循环格式对比 auto 3317.6ms（Some）/ standard 3211.4ms（Some）/ iso 3248.3ms（None）/ unix 4501.7ms（None）；核心 `compute_plan` RELATIVE latest 冷 3793.9 / 3813.2 / 3816.0ms（可见 3,079,156）；宿主 RPC `open_file` 448.3ms、`apply_view` RELATIVE latest 冷 3888.0ms / 热 41.4ms；环境 i5-13400（16 逻辑线程，默认 worker=4）、11GiB、rustc 1.101.0 release；临时测量程序与脚本已清理。
- [x] 1.3 产出 proposal.md / design.md / specs/latest-timestamp-scan/spec.md / tasks.md，包含替代方案对比、Q1 精确增量起点算法与边界、Q2 调用链/Rayon 同池内联证据、Q3 OnceLock/panic/重入/取消语义、Q4 可执行性能验收口径与回归、Q5 最小 diff 与缓存构造点确认、对抗式复核、可验收 WHEN/THEN 场景。

## 2. ATDD 验收测试（红）

- [x] 2.1 核心等价对拍单测：`latest_timestamp_parallel_matches_serial_baseline_across_blocks_and_encodings`（小/合成多块 fixture 覆盖稀疏/密集/缺失、跨 1MiB 块边界、UTF-8/GBK/UTF-16 LE/BE、CRLF/LF、BOM/仅 BOM/空、超长行、ISO/standard/US/time-only/unix 混合、非法/越界日期），测试内单线程参考实现对照 `serial_latest_timestamp_from`（复刻旧 `raw_lines` 逻辑），先红；`parse_time_for_filter` 四模式结果保持不变。
- [x] 2.2 增量/缓存/视图/重编码单测：扩展现有 `latest_timestamp_cache_survives_incremental_append_and_tracks_touched_last_line` 并新增：追加新行、补全无尾换行末行（改写最后时间戳）、追加空字节/仅换行、追加更晚/更早、旧缓存未初始化（保持未初始化不预填）、旧缓存已初始化结果为 `None`（`Some(&None)` 可扫后缀）、截断/重写被 `open_incremental` 拒绝并重建源空缓存、`cutoff_view`（含截到行中间/边界）、`reindex_with_encoding` 编码切换后重算、`from_memory`/`open_validated`/`open`/`open_incremental` 各路径一致；全部与 `serial_latest_timestamp_from(old_source, new_source, start_line)` 和全量重扫逐字段对拍（红）。
- [x] 2.3 增量计数证明：在扫描助手中加 `#[cfg(test)]` 仅测试构建的最小计数探针（按数据指针隔离的 Mutex 探针；生产构建使用零大小空计数器内联为空），断言旧缓存已初始化时 `open_incremental` 后缀扫描行数等于 `new.line_count() - start_line` 且远小于 `line_count()`，未全量重扫；全量 `latest_timestamp()` 与并发首次调用的初始化计数为 1（红）。
- [x] 2.4 并发/worker/嵌套单测：多线程 barrier 并发首次调用结果一致且只初始化一次；`configure_worker_limit(1)` / 2 / 4 / 16 / 默认池结果一致与无死锁（测试串行化并恢复原配置）；**直接在 `parallel::install` 闭包内调用 `source.latest_timestamp()`** 覆盖 worker=1/2/4 冷/热缓存，结果与直接调用一致且超时内完成（不能只在 `spawn_blocking` 中测）；`RELATIVE_TIME_FILTER` latest 锚点对拍（合法/非法配置、`exclude_older`、cutoff 边界、`anchor=now`、取消语义现状）与旧基线逐行一致（红）。
- [x] 2.5 性能与回归基准：1.3GB `/tmp/opencode/large_test.log` 复测新 `latest_timestamp()` 冷/缓存（worker=1/4/16 多次中位数）、`compute_plan` RELATIVE latest 冷/热、宿主 `apply_view` RELATIVE latest 冷/热（临时 Node `/rpc` 驱动）；小 fixture 256KB、4MB、空/仅 BOM、4MB 全行无时间戳测 worker=1 与旧参考/基线对照；验证 `worker=4` 冷 ≥2.0×、`worker=16` 冷 ≥3.0×（目标值见 design.md），小文件/缺时间戳 ≤10% 噪声或 ≤5ms 回退；原始数字记录到 `docs/BENCHMARKS.md`；临时 fixture/驱动清理，单测不写脆弱绝对耗时断言。

## 3. 实现

- [x] 3.1 `crates/loglayer-core/src/source.rs` 增加私有 `scan_latest_timestamp_from(&self, from_line: u64)`：`chunk_ranges_from(from_line)` + 每块 `chunk_iter`，在 `decode_cow` 前 `continue` 跳过 `idx < from_line`；每块只保留 `Option<NaiveDateTime>` 的 max，`ranges.len()<=1` 直接顺序扫描避免调度，多块 `parallel::install` + `par_iter().map().reduce(max)`；`from_line>=line_count`/空源返回 `None`。
- [x] 3.2 `latest_timestamp()` 保持 `OnceLock::get_or_init` 与公共签名不变，闭包调用 `scan_latest_timestamp_from(0)`；`parse_time_for_filter(..., "auto")` 固定不变、不改 `parse_time_for_filter`/`extract_auto_timestamp_fast` 或任何解析规则；`open_incremental` 仅在 `old.latest_timestamp.get()` 为 `Some` 时调用同一助手合并旧值并 `let _ = source.latest_timestamp.set(latest)`，旧缓存未初始化时不扫描不 set；`touched_last_line`/`start_line` 计算保持原样。
- [x] 3.3 确认未改动 `SourceFile` 公共 API/字段/序列化、`open_validated:768` 等所有构造路径仍 `OnceLock::new()`、`cutoff_view`/`reindex_with_encoding` 语义不变；只做 `source.rs` 最小局部 diff（及仅 `#[cfg(test)]` 探针），不触碰第 1/2/3 轮既有未提交改动。
- [x] 3.4 全部新增与既有测试转绿；按简洁原则确认无多余抽象/生产公共测试钩子，不改 `layers.rs` 过滤语义、协议/前端/依赖/版本。

## 4. 验证与文档

- [x] 4.1 运行 `cargo check --workspace`、`cargo test --workspace`、必要时 `cargo test -p loglayer-core` 相关用例、`npm run protocol:check`；保持既有未提交改动不回滚/不覆盖/不格式化；不 touch `access.rs`/`rpc.rs`/其它 OpenSpec 变更。
- [x] 4.2 复测 1.3GB 与小文件/增量回归基线并记录到 `docs/BENCHMARKS.md`（环境/命令/原始数字/中位数/加速比/说明，保留 Phase 1 基线对比与既有内容）；清理临时 fixture/驱动。
- [x] 4.3 勾选任务并运行 `npx --no-install openspec-cn validate optimize-latest-timestamp-scan --strict` 通过；不升版本号、不发布、不 commit、不归档。

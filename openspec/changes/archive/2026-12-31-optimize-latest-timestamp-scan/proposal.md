## Why

`RELATIVE_TIME_FILTER` 在 `anchor=latest` 时需要先得到全文件最大可解析时间戳（`SourceFile::latest_timestamp()`）：`layers.rs` 的 `compile_condition` 在每次 `apply_view` 规划阶段调用它。当前实现于 `OnceLock` 初始化闭包中在单线程里遍历 `raw_lines()`，逐行 `decode_cow` + `parse_time_for_filter(text, "auto")`。

在 1.3GB / 22,919,353 行实测文件上，单次冷调用约 3.29–3.32s，`compute_plan`（RELATIVE_TIME_FILTER latest，冷缓存）约 3.79–3.82s，宿主 `apply_view` RPC 冷路径约 3.89s；相比之下同一文件的打开/稀疏索引约 168–224ms、搜索约 53ms。相对时间最新锚点是目前单文件交互路径中最长的单一阻塞段（运行在宿主 `spawn_blocking` 中，仍占据用户可见延迟）。`time_index.rs` 的块级时间摘要已基于 `chunk_ranges_from(0)` + Rayon 并行扫描，但 `latest_timestamp` 尚未利用相同分块并行能力。

本次只优化性能，不改变任何过滤语义、缓存语义、编码/时间格式解析、协议字段与前端行为。

## What Changes

- 将 `SourceFile::latest_timestamp()` 的冷扫描改为按 `chunk_ranges_from(0)` 分块并行扫描（复用 `loglayer_core::parallel::install` 与现有 worker 上限），各块取最大可解析时间戳后归并；逐行解码与 `parse_time_for_filter(..., "auto")` 语义与单线程实现完全一致。
- 保持 `OnceLock<Option<NaiveDateTime>>` 缓存模型：首次调用并发安全且只实际初始化一次，后续调用 O(1) 命中。
- 保持增量追加（`open_incremental` 的旧值延续、仅扫后缀、touched last line、旧缓存未初始化时不预填）精确语义：后缀扫描复用同一分块扫描助手，按 `chunk_ranges_from(start_line)` + 块内行号过滤 `idx < start_line`（解码前跳过）实现逐行等价；同步覆盖 `cutoff_view` 独立缓存、`reindex_with_encoding` 清空缓存、`from_memory` / `open_validated` / `open` 空缓存初始化语义。
- 固定使用 `"auto"` 时间格式（与 `RELATIVE_TIME_FILTER` 的编译阶段及逐行 `relative_matches` 保持一致；该图层配置本身没有 `time_format` 字段），不改变 `parse_time_for_filter` 的 iso/standard/unix/auto 既有实现。
- 增加等价性、并发（含 `parallel::install` 内 worker=1/2/4 嵌套）、缓存、增量/截断/视图/重编码、worker 上限、测试构建最小计数探针与性能基线测试；只做 `source.rs` 内部最小局部 diff，不新增外部依赖、不改协议/前端/公共 API/版本号、不发布。

## Capabilities

### New Capabilities

- `latest-timestamp-scan`: 相对时间最新锚点所依赖的 `SourceFile::latest_timestamp()` 并行块扫描、结果等价、缓存/增量/视图/重编码语义、并发与 worker 上限约束。

### Modified Capabilities

无（`RELATIVE_TIME_FILTER` 的既有语义、配置校验与协议/前端行为保持不变）。

## Impact

- 核心：`crates/loglayer-core/src/source.rs`（`latest_timestamp` 与其内部扫描助手、`open_incremental` 后缀扫描复用）；复用 `crate::parallel::install`、`chunk_ranges_from`、`SourceFile::chunk_iter`、`decode_cow`、`time_index::parse_time_for_filter`。
- 测试：`crates/loglayer-core/src/source.rs` / `time_index.rs` / `layers.rs` 对应模块 `#[cfg(test)]` 单测（等价对拍、并发、缓存、增量/截断/视图/重编码、worker=1/多线程、嵌套调用、相对时间过滤语义）；不修改既有测试预期。
- 文档：`docs/BENCHMARKS.md` 记录 1.3GB 基线与本轮测量口径。
- 无协议生成类型/前端/依赖/版本号变化。

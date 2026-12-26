# Proposal

## Why

`RELATIVE_TIME_FILTER anchor=latest` 依赖全文件最大可解析时间戳，但当前实现有两处性能/缓存缺口，违反 `openspec/specs/relative-time-latest-anchor/spec.md`「缓存可跨调用复用并随追加增量更新」：

1. `crates/loglayer-core/src/layers.rs::latest_timestamp(source)` 每次构造条件（每次 `compute_plan`）都遍历并解码全文件所有行重新解析最大时间戳；大日志（1.3GB/2290 万行）上每次视图更新都要全量解析。
2. `crates/loglayer-local/src/state.rs::layers_allow_cache` 对任何 `RELATIVE_TIME_FILTER` 都禁用计划缓存，即使 `anchor=latest` 的 cutoff 在同一源版本内完全确定，导致同一视图重复 `apply_view` 也重新扫描文件。

先红：宿主测试 `relative_time_latest_reuses_cached_plan_for_same_source_version` 初始失败——相同 `anchor=latest` 视图连续应用两次，诊断 `pipeline.computed=2, memory_hit=0`（期望 `computed=1, memory_hit=1`）。

## What Changes

- `SourceFile` 增加 `latest_timestamp: OnceLock<Option<NaiveDateTime>>` 与 `latest_timestamp()` 方法：首次调用全量扫描并缓存；`cutoff_view`/`reindex_with_encoding` 重新计算；`open_incremental` 若旧版本已缓存，则以旧最大值为种子只扫描新增后缀（`touched_last_line` 时从旧末行开始）延续缓存。
- `layers.rs anchor=latest` 改用 `source.latest_timestamp()`，删除逐次全扫 helper。
- `layers_allow_cache` 仅对 `anchor != "latest"`（缺省/now）的相对时间过滤禁用计划缓存；`anchor=latest` 在同一源版本内允许复用计划缓存（追加换版本仍全量重算）。
- 新增核心增量/ cutoff 缓存测试、宿主计划缓存命中测试与 `layers_allow_cache` 策略单测。

## Capabilities

### Modified Capabilities

- `relative-time-latest-anchor`：最大时间戳按源版本缓存并随增量追加延续；`anchor=latest` 视图在同一源版本内可复用计划缓存。

## Impact

- 核心/宿主：`crates/loglayer-core/src/source.rs`、`crates/loglayer-core/src/layers.rs`、`crates/loglayer-local/src/state.rs`
- 无协议/前端变化、不改版本号。

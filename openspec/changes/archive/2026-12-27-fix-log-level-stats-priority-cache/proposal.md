# Proposal

## Why

`get_log_level_stats` 在原生宿主中实现偏离 `openspec/specs/log-level-stats/spec.md`：

1. **优先级错误**：`crates/loglayer-local/src/host.rs` 用 `re.captures(&text)` 只取每行**第一个**匹配的级别 token；`WARN slow then ERROR boom` 被计入 WARN 而非最高优先级 ERROR（同一行多级别应按 `FATAL > ERROR > WARN > INFO > DEBUG > TRACE` 归入最高级）。
2. **每次请求整文件重扫且持会话锁**：在当前 session 互斥锁内逐行 `decode_line + regex captures` 全量扫描；无缓存、无版本失效、无并发去重、无诊断计数。对 1.3GB/22.9M 行文件每次请求都会阻塞同会话可见行读取并耗费大量 CPU，违反该规范「统计缓存与失效」「并发统计请求去重」「诊断可观测/清理」要求及任务 2.7 单次扫描口径。

先红（`cargo test -p loglayer-local log_level_stats_uses_highest_priority`）：`WARN slow then ERROR boom` + `ERROR ERROR repeated` 等 6 行统计得到 `ERROR=1, WARN=1`（期望 `ERROR=2, WARN=0`），且 `cacheStats` 无 `level_stats` 条目。

## What Changes

- 核心新增 `loglayer_core::layers::count_log_levels(&SourceFile)`：单次遍历所有行，大小写不敏感词边界匹配，每行只计最高优先级级别（重复 token 只计一次）。
- `Session` 增加按源版本（`generation` + `size`）索引的 `level_stats_cache`；`GetLogLevelStats` 先查缓存，未命中时克隆 `Arc<SourceFile>` 后在会话锁外通过 `tokio::spawn_blocking` 计算，再按版本栅栏写回缓存（版本变化不写回过期结果）。
- 诊断 `cacheStats.level_stats` 记录 `memoryHit`/`computed`；`ClearCache` 同时清空会话级别统计缓存；`AppState::new` 预置 `level_stats` 指标键。
- 增补核心优先级单测与宿主缓存/失效/清理测试。

## Capabilities

### Modified Capabilities

- `log-level-stats`：原生宿主按最高优先级计数、按源版本缓存并避免持锁重扫，诊断可观测且清理缓存同步失效。

## Impact

- 核心/宿主：`crates/loglayer-core/src/layers.rs`、`crates/loglayer-local/src/state.rs`、`crates/loglayer-local/src/host.rs`
- 协议/前端无变化、不改版本号。

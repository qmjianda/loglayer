# Proposal

## Why

`log-level-stats` 规范要求 `clear_cache` 同时清空所有会话的级别统计缓存，且清理后下一次统计请求必须重新扫描（`computed` 增加）。轮 63 引入会话级单飞锁后，`GetLogLevelStats` 在单飞锁内于会话状态锁外扫描并随后回写 `session.level_stats_cache`，而 `ClearCache`（actor 写路径）只拿会话状态锁清空缓存、不等待在途单飞扫描：若清理发生在扫描进行中，扫描完成后会把结果回写缓存，导致 `ClearCache` 返回后下一次统计错误命中旧缓存而不重算（违反「清理缓存后重算」场景）。`time_summaries` 使用独立 `Arc` 快照替换不受此竞态影响，仅级别统计缓存存在陈旧回写。

先红：新增宿主测试 `clear_cache_waits_for_inflight_level_stats_and_invalidates_after`，持有会话 `level_stats_lock` 模拟在途扫描时调用 `ClearCache`，修复前 `ClearCache` 立即完成（断言「必须等待在途扫描」失败）。

## What Changes

- `ClearCache` 遍历会话时先按会话读取 `level_stats_lock` 并 `lock().await` 等待在途单飞扫描结束，再获取会话状态锁清空 `time_summaries` 与 `level_stats_cache`；等待期间不持有会话状态锁。
- 锁获取顺序统一为「单飞锁 → 会话状态锁」，与 `GetLogLevelStats` 一致，避免死锁。
- 新增宿主测试覆盖「在途扫描期间清理缓存必须等待、清理后下一次统计重新计算」；既有 `log_level_stats_uses_highest_priority_and_caches_by_source_version` 与当前读测试保持通过。

## Capabilities

### Modified Capabilities

- `log-level-stats`：`clear_cache` 必须等待在途级别统计单飞扫描结束后再清空缓存，清理后的下一次统计请求重新扫描。

## Impact

- 本地宿主：`crates/loglayer-local/src/host.rs`
- 协议/前端无变化、不改版本号。

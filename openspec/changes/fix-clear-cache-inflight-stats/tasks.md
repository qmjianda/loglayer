# Tasks

## 1. 复现（红）

- [x] 1.1 新增宿主 `clear_cache_waits_for_inflight_level_stats_and_invalidates_after`；修复前 `ClearCache` 立即完成（未等待在途单飞锁）。

## 2. 实现

- [x] 2.1 `ClearCache` 会话循环中先等待 `level_stats_lock` 释放，再持会话状态锁清空 `time_summaries` 与 `level_stats_cache`。

## 3. 验证

- [x] 3.1 新测试转绿且既有级别统计缓存/清理测试通过。
- [ ] 3.2 `cargo test --workspace`、`cargo check --workspace`、`perf_gate`、`openspec-cn validate --strict` 通过。
- [ ] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。

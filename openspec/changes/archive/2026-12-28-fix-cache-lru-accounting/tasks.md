# Tasks

## 1. 复现（红）

- [x] 1.1 `cache::tests::zero_byte_plan_results_are_accounted_and_evicted`：旧实现空结果 `used_bytes=0`，插入 20 条 entries=20 且零淘汰（先红）。
- [x] 1.2 `cache::tests::oversized_active_result_evicts_stale_entries`：旧实现超限结果直接返回，旧 `small` 条目仍保留（先红）。
- [x] 1.3 `cache::tests::cache_budget_counts_entry_and_key_overhead`：旧实现 `used_bytes == value.byte_size()` 未含固定开销（先红）。
- [x] 1.4 `registry.test.ts`「级别正则缓存命中刷新最近使用并淘汰最久未用级别」：旧实现 FIFO 淘汰命中过的首个级别（先红）。

## 2. 实现

- [x] 2.1 `cache.rs` 新增 `ENTRY_FIXED_BYTES`/`MAP_BUCKET_OVERHEAD_BYTES`/`entry_bytes`，`PlanCache::insert` 统一按条目实际开销核算。
- [x] 2.2 `PlanCache::insert` 超限活动结果分支移除同键并淘汰全部旧条目、清零 `used_bytes` 并累计 `evictions`。
- [x] 2.3 `registry.ts::getLevelMatcher` 命中时 `delete`+`set` 刷新最近使用序（与 `buildMatcher` 一致）。

## 3. 验证

- [x] 3.1 目标测试先红后绿；`cargo test --workspace`（311 passed）、`cargo check --workspace`、`perf_gate` 通过。
- [x] 3.2 前端 `npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run protocol:check`、`npm run build`、`npm test`（136 files / 899 tests）通过。
- [x] 3.3 `openspec-cn validate fix-cache-lru-accounting --strict` 通过并归档主规范。
- [x] 3.4 推送分支、PR CI 与 light E2E 全绿后合并。

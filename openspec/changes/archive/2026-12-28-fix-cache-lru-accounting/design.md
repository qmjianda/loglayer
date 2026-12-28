# Design

- **根因 1（零字节无界缓存）**：`PlanCache::insert` 以 `value.byte_size()` 作为条目占用；`LineBitmap` 空结果（0 个匹配）的 `byte_size()` 为 0，且条目/键/`Arc`/HashMap 开销未计入 `used_bytes`。`used_bytes` 恒不增长，`evict_over_budget` 永不触发，内存结果缓存失去预算约束。
- **根因 2（超限活动结果未清理旧缓存）**：`insert` 在 `bytes > capacity_bytes` 时直接 `return`，既有旧条目保留；规范 `cache-lru-eviction`「单活动结果超限」要求保留活动视图结果并淘汰其余旧结果（活动结果由 `Session` 持有，缓存不存它，但缓存内其余非活动条目必须被清除）。
- **根因 3（级别正则缓存 FIFO 漂移）**：`getLevelMatcher` 命中直接返回，未像 `buildMatcher` 那样 `delete`+`set` 刷新最近使用序；缓存满后高频级别仍按最初插入顺序被淘汰。
- **共享防线**：
  - `cache.rs` 新增 `ENTRY_FIXED_BYTES`、`MAP_BUCKET_OVERHEAD_BYTES` 与 `entry_bytes(key, value)`（饱和加法），统一用于插入/替换/超限判断；`insert` 超限分支统一清理条目、清零 `used_bytes` 并累计 `evictions`。
  - `registry.ts` 命中分支 `delete`+`set` 刷新 LRU 序，与 `matcherCache` 保持一致。
- **扫描结论**：
  - 后端有界/缓存状态扫描：`plan_cache`（本轮修复）、`stage_timings`（上限 128）、`cache_sources`（固定 3 键）、`time_summaries`（按图层时间格式键，随 generation）、`level_stats_cache`（单条目）、`conversions`（上限 64 已修剪）；`workspaces` 按工作区根缓存未设上限（跨大量不同根时增长，登记候选 P2）；`watch` 无独立长期缓存。
  - 前端缓存扫描：`createRenderCache`（条目上限 500，Map delete+set LRU）、`matcherCache`（256，LRU）、`levelMatcherCache`（64，本轮修 LRU）、`lineWindow` 行窗口（`MAX_CACHED_LINES=5000` 裁剪）、`useSearchHistory` / `presets` 持久化列表有上限或用户控制；`useBookmarks` 模块级 per-file 缓存（书签/预览/锚点）在文件关闭后未清理，长期大量打开/关闭文件会累积，登记候选 P2（保持本次范围聚焦，不修改既有书签隔离逻辑）。
- **不改变**：`PlanCache` 命中/未命中计数、`clear()`、`set_capacity_bytes` 收缩淘汰、现有 LRU 顺序与活动会话自行持有结果的行为；`renderLayers`/`createRenderCache` 缓存 key 与结果不变；级别正则编译参数（大小写不敏感、Unicode 词边界）不变。
- **验证**：旧 `cache.rs` 上 3 条新测试失败（`zero_byte_plan_results_are_accounted_and_evicted`、`oversized_active_result_evicts_stale_entries`、`cache_budget_counts_entry_and_key_overhead`）；旧 `registry.ts` 上 `级别正则缓存命中刷新最近使用并淘汰最久未用级别` 失败。修复后分别通过，并复用共享 `entry_bytes` 调整既有 LRU 测试容量假设。

# Proposal

## Why

- 宿主内存计划缓存 `PlanCache` 的占用只统计 `PlanResult::byte_size()`（位图字节数）。空匹配/空位图结果的 `byte_size()` 为 0，缓存键、`CacheEntry`、`Arc` 控制块与 HashMap 桶开销均未计入，导致这类结果被当作零占用：`used_bytes` 恒为 0、预算上限完全无法约束条目数，缓存 entries 与内存随不同搜索/过滤条件无界增长，违反 `cache-lru-eviction`「按字节上限执行 LRU 淘汰」与 `native-log-engine` 有界内存要求。
- 当新结果本身超过缓存预算时，`PlanCache::insert` 直接返回且不处理已有条目；活动结果虽由会话持有，但旧的非活动缓存结果仍占用预算，违反 `cache-lru-eviction`「单活动结果超限」时淘汰其余旧结果的语义。
- 前端 LEVEL 级别正则缓存 `getLevelMatcher` 命中时不刷新最近使用序，实际为 FIFO 而非 LRU；与同文件 `buildMatcher` 的 LRU 语义及 `render-throttling` 的有界 LRU 约定漂移，高频级别会被新级别挤出。

## What Changes

- `crates/loglayer-local/src/cache.rs` 新增共享 `entry_bytes` 核算（键长度 + 条目/键/`PlanResult`/`Arc`/HashMap 桶固定开销 + 位图字节数），`insert`/替换/淘汰统一使用该核算。
- `PlanCache::insert` 在结果超预算时移除同键旧条目并淘汰全部其余旧条目（清理 `used_bytes` 并累计 `evictions`），活动会话仍持有该结果。
- `frontend/src/rendering/registry.ts` 的 `getLevelMatcher` 命中时 `delete`+`set` 刷新最近使用序，与 `buildMatcher` 一致。
- 新增先红后绿测试：零字节空结果受预算约束并淘汰、超限活动结果淘汰旧条目、缓存占用包含条目/键固定开销；级别正则缓存命中刷新 LRU 并淘汰最久未用级别。

## Capabilities

### Modified Capabilities

- `cache-lru-eviction`：新增「缓存预算按条目实际开销核算且超限活动结果淘汰旧条目」Requirement。
- `level-renderer-caching`：修改「LEVEL 渲染器复用编译后的级别匹配正则」为命中刷新最近使用、淘汰最久未使用的 LRU 语义。

## Impact

- 仅 `crates/loglayer-local/src/cache.rs`、`frontend/src/rendering/registry.ts` 及对应测试；协议/README/HelpPanel/版本号/依赖无变化。
- 诊断 `usedBytes` 与 `cacheUsedBytes` 将包含条目开销（更接近真实内存占用）；LRU 淘汰语义不变。

# Tasks

## 1. 复现（红）

- [x] 1.1 新增宿主测试 `host::tests::log_level_stats_uses_highest_priority_and_caches_by_source_version`（优先级 + 缓存命中 + 版本失效 + ClearCache）；运行失败：`ERROR=1, WARN=1`（期望 `ERROR=2, WARN=0`），诊断无 `level_stats`。

## 2. 实现

- [x] 2.1 核心 `loglayer_core::layers::count_log_levels` 单次扫描、每行最高优先级（FATAL>ERROR>WARN>INFO>DEBUG>TRACE）、大小写不敏感词边界、重复 token 只计一次。
- [x] 2.2 `Session.level_stats_cache`（键 = source generation + size）与 `GetLogLevelStats` 缓存路径；未命中在 `spawn_blocking` 中会话锁外计算，按版本栅栏写回。
- [x] 2.3 诊断 `cacheStats.level_stats`（预置键 + `record_cache_source`）；`ClearCache` 清空会话级别统计缓存。

## 3. 验证

- [x] 3.1 核心单测 `layers::tests::level_stats_use_highest_priority_per_line` 与宿主测试转绿。
- [x] 3.2 `cargo test --workspace`、`cargo check --workspace` 通过；新变更 `openspec-cn validate --strict` 通过。
- [x] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。

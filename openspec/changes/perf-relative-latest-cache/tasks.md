# Tasks

## 1. 复现（红）

- [x] 1.1 新增宿主测试 `relative_time_latest_reuses_cached_plan_for_same_source_version`；初始失败：相同 `anchor=latest` 视图两次应用后 `pipeline.computed=2, memory_hit=0`（期望 1/1）。
- [x] 1.2 新增核心测试 `latest_timestamp_cache_survives_incremental_append_and_tracks_touched_last_line` 与 `relative_time_plan_cache_policy_allows_only_latest_anchor`。

## 2. 实现

- [x] 2.1 `SourceFile` 增加 `OnceLock<Option<NaiveDateTime>>` 最大时间戳缓存与 `latest_timestamp()`；`open`/`from_memory`/`cutoff_view` 初始化，`reindex_with_encoding` 重置，`open_incremental` 已缓存时仅扫描后缀延续。
- [x] 2.2 `layers.rs` `anchor=latest` 改用 `source.latest_timestamp()` 并移除逐次全扫 helper。
- [x] 2.3 `layers_allow_cache` 仅禁用 `anchor != "latest"` 的 `RELATIVE_TIME_FILTER`。

## 3. 验证

- [x] 3.1 新宿主/核心/策略测试转绿；全量测试通过。
- [ ] 3.2 `cargo test --workspace`、`cargo check --workspace`（无 warning）、`openspec-cn validate --strict` 通过。
- [ ] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。

# Proposal

## Why

`openspec/specs/time-index-append-reuse/spec.md` 要求「纯尾部 append（未触及最后一行）时保留 `time_index_cache`」，下一次全量分析应扩展而非重建。原生宿主 `watch::try_commit_refresh` 却对**任何**刷新（包括纯追加）都执行 `session.time_summaries = empty_time_summary_cache()`：

- 监视中的大文件启用 TIME_RANGE_FILTER 时，每次追加后下一次视图查询都重新对全文件构建块时间摘要（1.3GB 需全量解析）；
- 追加频繁（实时跟随日志）时持续全量重建，违背增量更新时间索引要求。

先红：`watch::tests::pure_append_extends_time_summaries_and_touched_last_line_clears` 初始失败——预置 `"auto"` 摘要后纯追加，`session.time_summaries` 中 `"auto"` 被清空（期望保留并与全量重建一致）。

## What Changes

- 核心新增 `time_index::extend_chunk_time_summaries(existing, source, format, cancel)`：保留旧末块之前（行起点对齐）的块，只并行重算旧末块（其字节尾部可能增长）及之后的新块；前缀不对齐或块数不合法时回退全量构建。
- `watch::WatchRefresh` 增加 `touched_last_line` 标记；`try_commit_refresh` 仅在 `change == "append" && !touched_last_line` 时对每个缓存格式增量扩展并保留摘要，`touched_last_line`/截断/替换/重写仍清空缓存（旧规范口径）。
- 新增核心扩展对拍（通过 watch 测试对比全量重建）与 touched_last_line 清空回归测试。

## Capabilities

### Modified Capabilities

- `time-index-append-reuse`：运行时块时间摘要缓存在纯追加时保留并增量扩展，补全末行/非追加清空。

## Impact

- 核心/宿主：`crates/loglayer-core/src/time_index.rs`、`crates/loglayer-local/src/watch.rs`
- 协议/前端无变化、不改版本号。

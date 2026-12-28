# Tasks

## 1. 复现（红）

- [x] 1.1 `host::tests::hot_read_paths_reject_same_size_in_place_rewrite_before_watch_refresh`：旧实现 `read_visible_lines` 返回混合新字节 `ALPHA/BETA/gamma` 先红（覆盖显示行、索引读取、搜索分页与级别统计）。
- [x] 1.2 `host::tests::hot_read_paths_reject_external_replacement_before_watch_refresh`：旧实现替换后仍返回旧内容 `alpha/beta` 先红。
- [x] 1.3 `host::tests::hot_read_paths_keep_serving_safe_append_prefix_before_watch_refresh`：锁定安全追加旧快照可读与刷新恢复语义。

## 2. 实现

- [x] 2.1 `Session::source_baseline_state`（Current/SafeAppend/Stale）与 `verified_append_meta` 缓存；`watch::try_commit_refresh`/编码提交/快速恢复清空缓存。
- [x] 2.2 `host::ensure_source_baseline_for_read` 共享栅栏接入 ReadVisibleLines/ReadDisplayRows/GetLinesByIndices/GetSearchResultsPage/GetLogLevelStats（含缓存命中与扫描后校验）。

## 3. 验证

- [x] 3.1 目标测试先红后绿；`cargo test --workspace`、`cargo check --workspace`、`perf_gate` 通过。
- [x] 3.2 `openspec-cn validate fix-hotpath-source-baseline --strict` 通过并归档主规范。
- [x] 3.3 推送分支、PR CI 与 light E2E 全绿后合并。

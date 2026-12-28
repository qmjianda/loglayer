# Tasks

## 1. 复现（红）

- [x] 1.1 `host::tests::coordinate_and_display_commands_reject_stale_source_before_watch_refresh`：旧实现刷新前坐标/折叠命令返回旧坐标（先红）。
- [x] 1.2 扩展现有 `hot_read_paths_keep_serving_safe_append_prefix_before_watch_refresh` 覆盖安全追加下 rank/范围命令继续服务旧快照。

## 2. 实现

- [x] 2.1 读路径 7 个坐标/rank 命令接入 `ensure_source_baseline_for_read`。
- [x] 2.2 actor 路径 `RevealPhysicalLine`、`SetHiddenRunExpanded`、`CollapseAllHiddenRuns` 接入共享栅栏并带 request_id 返回 stale。

## 3. 验证

- [x] 3.1 目标先红测试转绿；`cargo test --workspace`、`cargo check --workspace`、`perf_gate` 通过。
- [x] 3.2 `openspec-cn validate fix-stale-coordinate-baseline --strict` 通过并归档主规范。
- [x] 3.3 推送分支、PR CI 与 light E2E 全绿后合并。

# Tasks

## 1. 复现（红）

- [x] 1.1 `host::tests::get_file_info_and_workspace_snapshot_fence_stale_bookmark_resolution`（`#[cfg(unix)]`，沿用既有 Windows 映射截断边界）与跨平台 `state::snapshot_tests::stale_snapshot_fallback_keeps_line_and_marks_anchor_dangling_without_mutating_state`：旧实现同 inode 重写为更大内容后 `GetSnapshot` 将书签误重定位到新字节第 1 行（`left: 1, right: 0`）且 `GetFileInfo` 返回 `Ok` 而先红。

## 2. 实现

- [x] 2.1 共享源基线栅栏 `ensure_source_baseline_for_read` 迁至 `state.rs`（原 `host.rs` 调用方复用）。
- [x] 2.2 `AppState::file_snapshot_checked` 接入 `GetFileInfo` 读路径与 actor 分派路径：陈旧返回 `stale`，缺失返回 `not_found`。
- [x] 2.3 `Session::to_file_snapshot_with_stale_source` + `bookmarks_dto_stale_fallback`：陈旧快照保留旧行号并标记锚点悬空、不跨版本解析；`file_snapshot`/`workspace_snapshot` 接入。

## 3. 验证

- [x] 3.1 先红后绿：目标测试由失败转绿；`cargo test --workspace`、`cargo check --workspace`、`perf_gate` 通过。
- [x] 3.2 `openspec-cn validate fix-snapshot-stale-baseline --strict` 通过并归档主规范。
- [x] 3.3 推送分支、PR CI 与 light E2E 全绿后合并。

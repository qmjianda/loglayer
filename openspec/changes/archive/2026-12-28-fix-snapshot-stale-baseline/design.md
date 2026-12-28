# Design

## 共享防线

- 把原 `host.rs` 私有的 `ensure_source_baseline_for_read(session, file_id)` 迁至 `state.rs`（`pub(crate)`），保持既有错误形状（`Stale` + `fileId` + `reason=file_view_unavailable`）与 O(1) 常驻校验，所有源读取/派生计算/书签入口继续复用同一实现。
- `AppState::file_snapshot_checked(file_id) -> Result<Option<FileSnapshot>, RpcError>`：锁内先校验源基线，再构造快照；`None` 表示文件不存在，调用方映射 `not_found`。`GetFileInfo` 的读路径分派与 actor 分派都走该入口，避免两条路径语义漂移。
- `AppState::file_snapshot`（`workspace_snapshot`/`GetSnapshot` 使用）在构造快照前判定 `SourceBaselineState`，陈旧时走 `Session::to_file_snapshot_with_stale_source(file_id, true)`；`Session::to_file_snapshot` 保持 `false` 供新建/编码提交/CLI 打开等使用全新源且基线一致的内部提交路径。
- 陈旧回退 `bookmarks_dto_stale_fallback`：仅保留存储行键 `< 旧 line_count` 的书签，`line_index` 使用存储键（旧版本行号），已有锚点克隆后置 `dangling=true`，不调用 `resolve_anchor`、不读取新版本字节、不改写持久化锚点。刷新后恢复正常 `bookmarks_dto()` 解析，按新内容重定位。

## 边界与语义

- 安全追加（同一身份、旧前缀指纹一致）不被判为陈旧：`GetFileInfo` 正常返回旧快照，书签仍按旧快照解析；刷新后切换到新版本。
- 路径不可访问（`read_meta` 失败）时既有语义仍返回 `Current`，`unavailable` 状态可通过 `GetFileInfo` 读取，不改变不可访问恢复测试语义。
- 压缩派生源为不可变快照，不触发陈旧判定。
- 快照构造在陈旧时只多做一次 O(1) `stat`（无元数据变化时），不新增全文读取或内存分配增长。

## 测试与看护

- `host::tests::get_file_info_and_workspace_snapshot_fence_stale_bookmark_resolution`（`#[cfg(unix)]`，Windows 映射文件不可原地截断，沿用既有 stale 用例边界）：
  1. 旧实现先红：同 inode 截断重写为更大内容后 `GetSnapshot` 书签 `line_index` 变为 1（期望保持旧行 0），且 `GetFileInfo` 原返回 `Ok`。
  2. 修复后：陈旧 `GetSnapshot` 保留 `line_count=2`、书签 `line_index=0`、锚点 `dangling=true`；`GetFileInfo` 返回 `Stale` + `file_view_unavailable`；安全追加时 `GetFileInfo` 成功且书签停在旧行；`CheckFileWatch` 刷新后 `GetFileInfo` 返回 `line_count=3` 且书签重定位到第 1 行、锚点非悬空。
- `state::snapshot_tests::stale_snapshot_fallback_keeps_line_and_marks_anchor_dangling_without_mutating_state`（跨平台）：验证陈旧回退保留旧行号/注释、锚点悬空且不修改会话持久化锚点，正常路径仍解析非悬空。
- 回归测试随 `cargo test --workspace` 与 CI Rust ubuntu/windows、light E2E 常规门禁执行。

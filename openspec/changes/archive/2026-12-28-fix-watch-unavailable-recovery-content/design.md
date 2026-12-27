# Design

- **根因**：`unavailable` 恢复分支用 `recovering_unavailable` 绕过了 `ctime` 比较，却未验证源内容；rename 改 `ctime` 是正常现象，但同一分支也会吞掉“不可访问期间同大小同 mtime 内容改写”，导致快速路径返回旧快照并覆盖 `last_ctime_ns`，后续检查再也发现不了变化。
- **共享防线**：复用 `loglayer_core::source::file_content_fingerprint` 与 `SourceFile::content_fingerprint()` 的同一采样指纹契约（≤512KiB 全量、更大文件头尾+采样窗口），只在 `ctime` 不同且会话为 `unavailable` 时做一次校验；一致才允许快速恢复（保留原样移回不触发无谓重建与 `updating` 事件的既有语义），不一致或读取失败则走既有刷新流程分类为 `rewrite`/`append`/等。
- **性能**：仅 `unavailable` 恢复且 `ctime` 变化时读取源文件计算指纹，不在 `ready` 热路径增加开销。
- **验证**：先红新增 `host::tests::unavailable_recovery_refreshes_same_size_mtime_rewrite`（旧实现 `change="unchanged"` 失败），修复后转绿；既有 `watch_status_transitions_emit_events_without_duplicates` 覆盖未改写恢复快速路径仍只广播一条 `ready` 事件。

# Design

- **根因**：追加前的前缀指纹防线被写在 `snapshot.source.size >= 65536` 的增量分支内，小文件走 `open_full` 分支时跳过校验，导致同 inode 截断改写为更大内容被误归类为 `append`。
- **共享防线**：`source.rs` 抽出 `content_prefix_matches(data, prefix_len, expected) -> bool`，供 `open_incremental` 与公开方法 `SourceFile::prefix_matches_fingerprint(prefix_len, expected)` 共用；前缀长度超过当前数据或 usize 转换失败一律返回 false，避免越界。
- **分类纠正**：`watch.rs` 新增 `open_full_verified`，用于小文件追加与增量回退分支；`open_full` 后用 `prefix_matches_fingerprint(old_size, old_fingerprint)` 校验旧前缀，未变化保持 `append`（保留小文件重新检测编码的既有行为），变化则升级为 `rewrite`（提交后重置 `appended_total`、递增 `watch_generation`），与 `AppendConflict` 分支语义一致。
- **性能**：仅小文件（<64KiB）或增量失败回退时做一次既有采样指纹计算，开销 O(≤64KiB) 且不改变大文件增量热路径。
- **验证**：先红 watch 单元测试与宿主端到端测试（旧代码得到 `append`），修复后转绿；核心单测覆盖前缀一致/改写/超长/空前缀边界；不引入依赖或协议变更。

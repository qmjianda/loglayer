# Spec Delta

## ADDED Requirements

### Requirement: 追加前校验旧前缀指纹并在改写时按重写重建

文件监视判定为追加并尝试增量扩展前，宿主 MUST 校验旧文件前缀内容与上一版本记录的指纹一致（`SourceFile` 打开时记录：≤512KiB 全量 SHA-256；更大的文件取首尾 16KiB 与均匀 32 个 16KiB 采样窗口）。前缀不一致（例如同 inode 的 copytruncate/原地重写，即使新文件更大）MUST 拒绝增量扩展、按 `rewrite` 全量重建并重置新增行计数；正常纯追加 MUST 继续走增量索引。

#### Scenario: 同 inode 更大内容原地重写

- **WHEN** 已打开的大日志文件在同一 inode 上被截断并改写为更大且不同的内容后触发监视刷新
- **THEN** 刷新结果 `change` 为 `rewrite` 而不是 `append`
- **AND** 行数、行文本、可见结果与重新打开同一文件完全一致
- **AND** 新文件的行数不计为旧文件的新增行

#### Scenario: 正常追加仍增量扩展

- **WHEN** 文件仅在尾部追加新行且旧前缀内容未变
- **THEN** 前缀指纹校验通过并继续使用增量索引
- **AND** 刷新结果与全量重算一致

#### Scenario: 增量入口直接拒绝改写前缀

- **WHEN** 对已记录指纹的 `SourceFile` 执行 `open_incremental` 且新文件前缀指纹不一致
- **THEN** 返回 `CoreError::AppendConflict` 且不修改旧索引

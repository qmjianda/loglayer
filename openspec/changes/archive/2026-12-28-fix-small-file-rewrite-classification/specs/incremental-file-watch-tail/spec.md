# incremental-file-watch-tail Delta

## ADDED Requirements

### Requirement: 小文件同 inode 重写同样按 rewrite 归类

文件监视对任意大小文件（含小于增量阈值的文件）判定为追加前，MUST 使用与增量路径共用的旧前缀内容指纹校验确认旧前缀未被改写；前缀不一致（例如同 inode 截断后重写为更大内容）MUST 归类为 `rewrite`，提交后重置累计新增行数（`appendedTotal=0`）并递增 `watch_generation`，不得报告为 `append` 或累计虚假新增行；前缀一致的正常追加保持 `append` 语义不变。

#### Scenario: 小文件同 inode 更大内容重写

- **WHEN** 已打开的 `<64KiB` 日志文件在同一 inode 上被截断并重写为更大的不同内容后触发监视刷新
- **THEN** 刷新结果 `change` 为 `rewrite` 而不是 `append`
- **AND** `CheckFileWatch` 返回的 `FileWatchStatus.change` 为 `rewrite` 且 `appendedTotal` 为 0
- **AND** 行数与行文本与新文件一致，不累计旧文件重写产生的虚假新增行数

#### Scenario: 小文件正常追加仍为追加

- **WHEN** 小文件仅尾部追加新行且旧前缀内容未变
- **THEN** 刷新结果 `change` 保持 `append`
- **AND** 新增行计数与追加行数一致

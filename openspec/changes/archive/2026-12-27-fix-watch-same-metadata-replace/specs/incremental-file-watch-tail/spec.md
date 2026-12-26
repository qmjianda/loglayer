# Spec Delta

## ADDED Requirements

### Requirement: 未变化快速路径必须校验文件身份

监视检查判断文件“未变化”前 MUST 同时满足大小、mtime 与文件身份（Unix dev/ino）均与基准一致；身份变化时即使大小与 mtime 相同 MUST 按 `replace` 重建源并发布新内容，不得继续返回旧 mmap 行内容或旧 `watch_change`。

#### Scenario: 同大小同 mtime 的轮转替换

- **WHEN** 已打开文件被替换为大小相同、mtime 与原文件相同但 inode 不同的新文件（内容不同）
- **THEN** `CheckFileWatch` 后读取的行内容为新文件内容，且 `watch.change == "replace"`
- **AND** 若大小/mtime/身份均未变化，快速路径仍返回 unchanged 且不重建源

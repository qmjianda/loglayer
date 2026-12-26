# Spec Delta

## ADDED Requirements

### Requirement: 文件身份在所有受支持平台可用

文件监视基准/比较与非法日志转换快照 MUST 获取平台文件身份：Unix 使用 `dev/ino`，Windows MUST 使用卷序列号与文件索引（`volume_serial_number`/`file_index`）映射到 `file_dev/file_ino` 或 `device/inode`；只有目标平台不提供身份能力时才允许回退零值。Windows 上同路径替换必须能够基于身份变化被识别。

#### Scenario: Windows 文件身份非零

- **WHEN** 在 Windows 上对临时文件调用 `watch::read_meta` 或 `text_validation::file_identity`
- **THEN** 返回的 dev/ino（或 device/inode）至少一项非零

#### Scenario: 监视基准与刷新身份一致

- **WHEN** Windows 上打开文件（`Session::open`）后调用 `CheckFileWatch` 读取同一文件
- **THEN** 会话 `file_dev/file_ino` 与 `read_meta` 返回的身份一致，身份未变且大小/mtime 未变时走未变化快速路径

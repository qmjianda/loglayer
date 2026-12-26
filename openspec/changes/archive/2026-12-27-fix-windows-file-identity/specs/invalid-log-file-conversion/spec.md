# Spec Delta

## ADDED Requirements

### Requirement: 转换快照在 Windows 上使用文件身份检测替换

转换快照 MUST 在 Unix 与 Windows 平台都记录并校验文件身份（Windows 使用稳定的 `creation_time`）；源文件在确认后被替换为大小/内容可能相同但身份不同的文件时 MUST 拒绝过期快照；仅平台完全不提供身份能力时允许身份字段为零并依赖大小/哈希校验。

#### Scenario: Windows 快照身份非零

- **WHEN** 在 Windows 上对临时日志调用 `inspect_log_file` 或 `file_identity`
- **THEN** 快照 `device`（创建时间）非零，可用于替换检测

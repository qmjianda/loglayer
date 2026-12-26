# Spec Delta

## ADDED Requirements

### Requirement: 流式转换校验实际读取的前缀哈希

非法日志转换在预检后流式读取确认截止前缀时 MUST 对实际读取字节累计 SHA-256，并在发布派生文件前与确认快照的 `sha256` 比对；若不一致（包括同 inode/同大小的原地改写）MUST 返回 `SourceChanged` 且清理全部临时与已发布产物，不得返回与确认快照不符的派生内容。仅追加到 `cutoff_byte` 之后的内容 MUST NOT 影响该哈希或触发误报。

#### Scenario: 预检后原地改写被拒绝

- **WHEN** `inspect_log_file` 确认快照后，转换为截止前缀流式读取期间源文件首字节被原地改写（inode/大小不变）
- **THEN** 转换返回 `SourceChanged`
- **AND** 受管输出目录不残留派生文件、记录或临时文件

#### Scenario: 确认后追加不误报

- **WHEN** 确认后仅在 `cutoff_byte` 之后追加内容
- **THEN** 转换只读取/哈希并转换截止前缀，成功返回且不包含追加内容

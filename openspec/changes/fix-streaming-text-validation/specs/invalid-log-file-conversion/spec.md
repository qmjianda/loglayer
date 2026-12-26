# Spec Delta

## ADDED Requirements

### Requirement: 校验/检查/转换分块流式读取且堆内存有界

打开/切换编码前的完整严格校验、`inspect_text_file` 完整检查（含快照哈希）与 `convert_invalid_log` 转换 MUST 以固定大小分块读取源文件，不得把整文件或整个截止前缀读入堆内存；峰值堆占用不得随文件大小线性增长。跨块的多字节字符、UTF-16 代理对、NUL 与非法字节统计/替换结果 MUST 与整段读取一致。

#### Scenario: 大文件校验/检查/转换内存有界

- **WHEN** 对 32MiB 合法或非法日志执行 `validate_log_file`、`inspect_log_file` 与 `convert_log_file_snapshot`
- **THEN** 单次操作的峰值堆分配明显低于文件大小（32MiB 文件 <12MiB）
- **AND** 统计、快照哈希与派生输出内容与整段处理一致

#### Scenario: 分块边界不改变结果

- **WHEN** UTF-8/UTF-16LE/UTF-16BE/Windows-1252/GBK 的非法字节、NUL、多字节字符或代理对落在 1 字节、非对齐或 1MiB 分块边界
- **THEN** 分块扫描的非法字节/NUL/字符/控制字符统计、预览、输出字节数与输出哈希与整段扫描完全一致
- **AND** 输出派生内容逐字节一致

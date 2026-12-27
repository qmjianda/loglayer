# Spec Delta

## ADDED Requirements

### Requirement: gzip 解压缓存必须在源内容或文件身份变化时失效

准备 gzip 解压缓存时，缓存快照键 MUST 同时覆盖源文件内容采样指纹与文件元数据/身份（mtime、大小、Unix dev/ino/ctime、Windows creation_time），MUST NOT 仅以 mtime+size 判定缓存可复用。当源 `.gz` 内容被改写（包括同大小、同 mtime 的原地改写或恢复 mtime 的替换/同步）后再次准备或打开、工作区搜索该 `.gz` 文件时，MUST 生成新的解压缓存并返回/索引最新解压内容，同时清理旧的过期解压缓存；源内容与文件身份均未变化时 MUST 继续复用既有缓存文件。

#### Scenario: 同大小同 mtime 内容改写不复用旧缓存

- **WHEN** 打开 `.gz` 后源文件被替换为同压缩大小、不同文本内容的合法 gzip，并将 mtime 恢复为原值
- **THEN** 再次 `materialize_gzip` 返回新的解压缓存路径且内容为新文本
- **AND** 重新 `open_file` 读取内容为新文本

#### Scenario: 未变化源复用缓存

- **WHEN** 同一未变化的 `.gz` 文件连续两次调用 `materialize_gzip`
- **THEN** 两次返回同一解压缓存路径且读到的内容与原始日志一致
- **AND** 旧快照缓存被清理

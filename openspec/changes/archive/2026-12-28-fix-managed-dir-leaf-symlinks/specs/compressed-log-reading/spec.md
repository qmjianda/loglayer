# compressed-log-reading Delta

## ADDED Requirements

### Requirement: gzip 解压缓存条目不得复用预置符号链接

gzip 解压缓存（工作区 `.loglayer/decompressed/` 与按用户隔离的回退目录）MUST 仅复用真实普通文件缓存条目；预置的符号链接、目录或其他非普通文件占位 MUST NOT 被当作有效缓存读取，MUST 仅移除该条目/链接本身（绝不跟随链接目标、不改写外部文件），随后重新解压源 `.gz` 到新的普通文件。

#### Scenario: 预置缓存条目为外部文件符号链接

- **WHEN** 工作区 `.loglayer/decompressed/<source_id>-<snapshot>.log` 被预置为指向外部文本文件的符号链接，随后打开对应 `.gz` 日志
- **THEN** 宿主不读取该外部文件作为日志内容
- **AND** 缓存条目被重新生成的普通解压文件替换，日志内容与 gzip 原始内容一致
- **AND** 外部目标文件内容保持不变

#### Scenario: 正常缓存条目继续复用

- **WHEN** 缓存条目是此前成功解压生成的真实普通文件且源快照未变化
- **THEN** 继续直接复用该缓存条目，不重复解压

# Spec Delta

## ADDED Requirements

### Requirement: 合法 gzip 打开失败同样清理派生解压缓存

对 `.gz` 文件的打开流程 MUST 在解压成功后任何失败路径（严格内容校验失败、请求编码不支持、编码校验取消/IO 错误、源索引打开失败）清理本次/该源快照的派生解压文件，并在目录为空时移除 `.loglayer/decompressed`；原始 `.gz` 文件 MUST NOT 被删除或修改。失败后文件不得出现在已打开文件会话中。

#### Scenario: gzip 内容是非法日志

- **WHEN** 打开内容为合法 gzip、但解压后含 NUL 字节（严格校验返回 invalid）的 `.log.gz`
- **THEN** 打开返回 `invalid_text_file` 错误
- **AND** `.loglayer/decompressed` 下不残留该快照的派生文件

#### Scenario: gzip 请求不支持的编码

- **WHEN** 打开内容合法的 `.gz` 文件并指定未知编码
- **THEN** 打开返回输入错误且 `decompressed` 目录不残留派生文件
- **AND** 原始 `.gz` 文件保持不变

# Spec Delta

## ADDED Requirements

### Requirement: gzip 多成员流完整解压

`.gz` 日志解压 MUST 解码文件中的全部 gzip 成员（RFC 1952 允许成员顺序拼接），并按拼接顺序得到完整文本内容；任一成员损坏/Magic 非法 MUST 视为损坏 gzip 返回明确错误并清理临时与目标文件，不得留下部分解压内容。

#### Scenario: 多成员 gzip 完整解压

- **WHEN** 把分别压缩 `member1 line\n` 与 `member2 line\n` 的两个 gzip 成员拼接为一个 `.gz` 日志
- **THEN** 解压缓存文件内容恰为 `member1 line\nmember2 line\n`
- **AND** 会话索引/读取到两行完整内容

#### Scenario: 损坏 gzip 仍失败清理

- **WHEN** 打开非 gzip 字节或成员损坏的 `.gz` 文件
- **THEN** 返回明确错误且不残留目标/临时解压文件

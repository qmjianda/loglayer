## ADDED Requirements

### Requirement: 转换回退目录安全隔离与校验

转换输出优先写入源目录 `.loglayer/converted`；该路径因符号链接/普通文件占位/不可写而不可用时 MUST 回退到 `<temp>/loglayer-<scope>/converted`，回退目录 MUST 按用户隔离并经共享防线校验（拒绝符号链接、Unix 私有权限、可写）；校验失败 MUST 返回错误而不是沿用不安全路径。启动清理 MUST 仅清理通过校验的私有回退目录，不得跟随符号链接清理外部目录；符号链接 `.loglayer/converted` MUST NOT 在外部目标中预先创建目录。

#### Scenario: 转换回退目录符号链接被拒绝

- **WHEN** 源目录 `.loglayer` 不可用且系统临时目录下用户作用域路径被预置为指向外部目录的符号链接
- **THEN** 解析转换输出目录返回错误
- **AND** 外部目标目录不创建 `converted` 目录或写入文件

#### Scenario: 启动清理不跟随符号链接

- **WHEN** `cleanup_startup_conversions` 运行时回退作用域目录为符号链接
- **THEN** 不删除符号链接目标内的任何文件

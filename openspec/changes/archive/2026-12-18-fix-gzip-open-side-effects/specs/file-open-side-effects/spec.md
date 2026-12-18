# Spec Delta

## ADDED Requirements

### Requirement: 损坏 gzip 打开失败无工作区/缓存副作用

`open_file` 处理 gzip 日志时 SHALL 在解压与编码解析成功后才切换工作区/初始化缓存；损坏或截断的 gzip MUST 返回失败且不切换工作区、不创建 `.loglayer` 目录或数据库。`materialize_gzip` 对损坏 gzip MUST NOT 回退到临时目录重试，并 SHALL 清理本次新建的空缓存目录；合法 gzip 仍按原语义解压到工作区缓存并打开。

#### Scenario: 打开损坏 gzip

- **WHEN** 调用 `open_file("bad-gz", <含非 gzip 内容的 .log.gz>)`
- **THEN** 返回 False
- **AND** `_workspace_dir` 保持原值，文件目录不创建 `.loglayer`

#### Scenario: 合法 gzip 正常打开

- **WHEN** 打开包含两行日志的合法 `.log.gz`
- **THEN** 触发 fileLoaded 且 lineCount 为 2
- **AND** 工作区切换为该文件所在目录

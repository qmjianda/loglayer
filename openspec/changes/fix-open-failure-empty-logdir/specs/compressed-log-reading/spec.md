# Spec Delta

## ADDED Requirements

### Requirement: 失败打开不遗留新建的空 `.loglayer` 目录

打开 `.gz` 文件失败（非 gzip/损坏成员、严格校验失败、未知编码或源索引失败）MUST 清理本次新建的派生缓存与 `.loglayer/decompressed`，且当工作区 `.loglayer` 目录为本次打开新建时 MUST 一并移除空目录；若 `.loglayer` 在打开前已存在（即使为空）或包含其他文件 MUST 保留。成功打开时的解压缓存复用/清理语义保持不变。

#### Scenario: 损坏 gzip 不创建工作区目录

- **WHEN** 在无 `.loglayer` 的目录内打开一个非法 gzip 文件
- **THEN** 打开失败且不打开文件会话
- **AND** 该目录下不存在 `.loglayer` 目录（无残留 `decompressed`/临时文件）

#### Scenario: 合法 gzip 校验或编码失败不创建空目录

- **WHEN** 打开合法 gzip 但内容校验失败或指定未知编码
- **THEN** 打开失败且 `.loglayer/decompressed` 无残留文件
- **AND** 若 `.loglayer` 原本不存在则同样不残留空的 `.loglayer` 目录

#### Scenario: 已存在的 .loglayer 目录保留

- **WHEN** 工作区在打开失败前已存在 `.loglayer`（含工作区文档）
- **THEN** 失败清理只删除本次派生缓存，不删除已有 `.loglayer` 或其中文件

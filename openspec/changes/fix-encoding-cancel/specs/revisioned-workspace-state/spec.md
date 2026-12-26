# Spec Delta

## ADDED Requirements

### Requirement: 编码切换请求可取消且取消后不得提交

`SetFileEncoding` 任务 MUST 使用请求自身的取消令牌（而不是另建不可被 RPC 取消的令牌）；RPC `Cancel`、连接关闭或新请求取代时 MUST 取消该任务；任务完成前/actor 提交前若令牌已取消 MUST 返回 `Cancelled` 且保持会话编码、源版本、索引与渲染结果不变，不得发出 `FileLoaded` 或提交新编码。

#### Scenario: 取消进行中的编码切换

- **WHEN** 对已打开 UTF-8 文件发起 `set_file_encoding` 切换到 GBK，请求进入 dispatch 后发送 RPC `Cancel`
- **THEN** 请求返回 `Cancelled` 分类
- **AND** 会话编码保持 `utf-8`、未提交新源版本

#### Scenario: 新编码请求取代旧请求

- **WHEN** 旧编码切换任务尚有在途计算时发起新的编码切换
- **THEN** 旧任务令牌被取消且其迟到 CommitEncoding 被拒绝，仅最新请求按栅栏提交

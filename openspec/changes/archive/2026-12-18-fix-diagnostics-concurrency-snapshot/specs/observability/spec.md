# Spec Delta

## ADDED Requirements

### Requirement: 诊断接口并发安全快照

`get_diagnostics` SHALL 在并发打开/关闭文件、管线提交与 worker 更新时间期间返回稳定 JSON 快照，不得因会话表变动、会话属性并发置空或计时字典并发写入而抛异常。实现 MUST 先复制会话表条目再遍历，并在每个会话的 `read_lock` 内一次性读取可空会话属性与复制计时数据。

#### Scenario: 遍历期间会话表变动

- **WHEN** `get_diagnostics` 遍历期间另一个文件会话被并发加入或移除
- **THEN** 调用不抛 `RuntimeError`，返回的 `sessions` 为遍历开始时的条目快照

#### Scenario: 管线提交并发置空匹配集

- **WHEN** 管线线程在诊断读取 `search_matches` 期间将其由数组置为 `None`
- **THEN** 诊断对已读取引用计算出匹配数（或 0）而不抛 `TypeError`

#### Scenario: worker 计时字典并发更新

- **WHEN** 诊断返回期间 pipeline worker 继续写入 `timing` 字段
- **THEN** 序列化读取的是稳定副本，响应结构与字段保持不变

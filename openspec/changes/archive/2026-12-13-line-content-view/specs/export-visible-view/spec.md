# export-visible-view Delta

## ADDED Requirements

### Requirement: 导出一致快照与内容变换

系统 SHALL 在 `session.read_lock` 内收集导出内容，并在收集前后校验 watch baseline。若文件在导出过程中发生变化，返回 `file_view_unavailable`，不得输出新旧内容混合的结果。导出内容 MUST 应用与视图相同的 LOGIC/Transform。

#### Scenario: watch 期间导出一致

- **WHEN** 文件处于 watch 模式，且导出期间发生 append 或轮转
- **THEN** 导出要么基于同一快照完成
- **AND** 要么返回 `file_view_unavailable`
- **AND** 不得混入新旧文件内容

#### Scenario: Transform 图层导出

- **WHEN** 会话启用 LOGIC/Transform 图层
- **THEN** 导出内容与屏幕可见内容一致
- **AND** 被变换屏蔽的原文不出现在导出文件中

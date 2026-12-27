# export-visible-view Delta

## MODIFIED Requirements

### Requirement: 导出一致快照与内容变换

系统 SHALL 在导出快照创建时记录源文件身份/元数据与内容采样指纹基线，并在写出前、写出后校验该基线。若源文件在导出前已被替换/改写，或在导出过程中发生变化，系统 MUST 中止导出并返回 `unavailable` 错误（message 为 `file_view_unavailable`），不得输出新旧内容混合结果，也不得保留未完成的导出文件。导出内容 MUST 应用与视图相同的 LOGIC/Transform。

#### Scenario: 导出前源文件已变化

- **WHEN** 文件打开后，外部进程替换或原地改写源文件，随后用户执行导出
- **THEN** 导出返回 `unavailable` 且 message 为 `file_view_unavailable`
- **AND** 浏览器导出不返回内容，文件导出不创建输出文件

#### Scenario: 导出过程中源文件发生变化

- **WHEN** 流式导出期间外部进程替换或改写源文件
- **THEN** 导出在写出后校验基线失败并返回 `file_view_unavailable`
- **AND** 不得向用户交付已完成文件或混合内容

#### Scenario: 源文件未变化

- **WHEN** 源文件内容与元数据在导出期间保持不变
- **THEN** 三种格式导出成功且内容与视图一致
- **AND** 文件导出返回目标路径

#### Scenario: watch 期间导出一致

- **WHEN** 文件处于 watch 模式，且导出期间发生 append 或轮转
- **THEN** 导出要么基于同一快照完成
- **AND** 要么返回 `file_view_unavailable`
- **AND** 不得混入新旧文件内容

#### Scenario: Transform 图层导出

- **WHEN** 会话启用 LOGIC/Transform 图层
- **THEN** 导出内容与屏幕可见内容一致
- **AND** 被变换屏蔽的原文不出现在导出文件中

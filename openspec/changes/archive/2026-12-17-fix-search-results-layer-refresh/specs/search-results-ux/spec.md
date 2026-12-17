# Spec Delta

## ADDED Requirements

### Requirement: 管线结果变化后刷新搜索结果列表

当后端处理结果更新（`fileLoaded` / `pipelineFinished`）导致可见行集或行内容变化时，搜索结果列表 SHALL 重新加载结果以刷新隐藏标记、可视索引与预览内容；MUST NOT 继续展示过期的 hidden 状态。匹配集合/搜索条件/文件变化沿用现有重置规则。

#### Scenario: 过滤层变化使匹配行被隐藏

- **WHEN** 搜索结果第 1 条当前可点击，随后用户启用过滤层使该匹配行被隐藏
- **THEN** 管线完成后搜索结果列表重新请求第一页
- **AND** 该结果行显示为已隐藏且不可点击

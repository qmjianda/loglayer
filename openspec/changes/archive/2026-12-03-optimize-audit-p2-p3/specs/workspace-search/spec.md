# workspace-search

## ADDED Requirements

### Requirement: 大结果集离屏渲染

系统 SHALL 对工作区搜索结果行使用浏览器离屏渲染提示（`content-visibility: auto`），减少大量结果时的布局/绘制开销。

#### Scenario: 1000 条结果

- **WHEN** 工作区搜索返回大量结果
- **THEN** 屏幕外结果行不参与完整布局与绘制
- **AND** 滚动到结果时仍可正常点击

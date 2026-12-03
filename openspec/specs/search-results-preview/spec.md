# search-results-preview Specification

## Purpose

让搜索结果分页只读取所需匹配行，并正确标记被过滤层隐藏的匹配，避免预览响应体随首尾跨度放大。

## Requirements

### Requirement: 批量结果页

系统 SHALL 通过单次批量请求返回一页搜索结果的 rank、visual index、预览内容与可见性，不得按首尾行号读取整段，也不得逐行请求索引转换。

#### Scenario: 稀疏匹配

- **WHEN** 一页 11 条匹配分布在 90 万行范围内
- **THEN** 只读取并传输这 11 条匹配内容，响应体不随首尾跨度增长

#### Scenario: 分页滚动

- **WHEN** 用户滚动到结果列表底部
- **THEN** 按下一页 rank 请求并追加，不重复加载已有页

### Requirement: 隐藏匹配可见性

系统 SHALL 标记被过滤层隐藏的搜索结果；隐藏行不得跳转到错误的可见行。

#### Scenario: 点击隐藏匹配

- **WHEN** 搜索结果对应 physical 行不在当前可见行集中
- **THEN** 结果行显示“被过滤隐藏”
- **AND** 点击不会跳转到相邻可见行

#### Scenario: 点击可见匹配

- **WHEN** 结果行可见
- **THEN** 跳转到其 visual index 并高亮

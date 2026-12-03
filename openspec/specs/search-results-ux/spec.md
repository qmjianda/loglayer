# search-results-ux Specification

## Purpose

在搜索结果出现后合理分配侧栏空间，并让被截断的长行可以通过悬停查看完整内容，提升检索结果的阅读效率。

## Requirements

### Requirement: 结果出现后让出侧栏空间

系统 SHALL 在搜索已有匹配时隐藏搜索技巧区，清空搜索后恢复，避免结果列表被技巧区挤压。

#### Scenario: 有结果时隐藏技巧

- **WHEN** 搜索返回至少一条匹配
- **THEN** 侧栏不显示“搜索技巧”区
- **AND** 结果列表获得剩余高度

#### Scenario: 清空后恢复技巧

- **WHEN** 用户清空搜索
- **THEN** “搜索技巧”区重新显示

### Requirement: 长行完整内容可见

系统 SHALL 为搜索结果行提供完整内容 tooltip，避免仅靠截断文本判断命中。

#### Scenario: 悬停长结果

- **WHEN** 用户悬停一条被截断的搜索结果
- **THEN** tooltip 显示完整行内容
- **AND** 隐藏结果同时说明“被过滤层隐藏”

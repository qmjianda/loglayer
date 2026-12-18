# Spec Delta

## ADDED Requirements

### Requirement: 切换面板时防抖上下文隔离

搜索防抖 SHALL 按面板上下文隔离：`useSearch` 以激活面板 id 作为防抖 reset key，切换面板时 MUST 立即采用目标面板当前查询，不得沿用上一面板的防抖值。切回已访问面板时 MUST 保留其 `currentMatchRank/currentMatchIndex` 与 `isSearching` 状态（仅当该面板自身查询真正变化时才重置导航位置）；后端同步 MUST 使用目标面板当前查询。

#### Scenario: 切回面板保留导航位置

- **WHEN** 面板 p2 查询为 beta 且当前匹配 rank=1，用户切到 p1 再切回 p2
- **THEN** p2 的 currentMatchRank 仍为 1、currentMatchIndex 保持不变
- **AND** 不因切换面板进入 isSearching=true

#### Scenario: 防抖按面板上下文切换

- **WHEN** `useDebouncedValue` 的 resetKey 从 p1 变为 p2 且值从 alpha 变为 beta
- **THEN** 立即返回 beta，不等待防抖窗口
- **AND** 在 p2 内继续输入仍按原防抖延迟更新

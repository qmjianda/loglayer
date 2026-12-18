# Spec Delta

## ADDED Requirements

### Requirement: 搜索导航异步响应按文件与面板隔离

F3/Shift+F3 搜索匹配导航与搜索结果 rank 跳转在等待后端响应期间，若用户切换文件或面板，SHALL 丢弃迟到的旧响应并返回 -1，MUST NOT 更新面板 `currentMatchRank` 或将旧文件行索引交给调用方滚动当前文件；同文件同面板正常导航保持不变。

#### Scenario: F3 导航等待期间切换文件

- **WHEN** 在文件 A 面板 P1 发起下一匹配导航，`getNearestSearchRank` 返回前切换到文件 B 面板 P2
- **THEN** 调用返回 -1
- **AND** 不再请求 `getSearchMatchIndex`，P1 的 rank 保持不变

#### Scenario: rank 跳转等待期间切换文件

- **WHEN** 在文件 A 点击结果跳转 rank 2，`getSearchMatchIndex` 返回前切换到文件 B
- **THEN** 调用返回 -1
- **AND** P1 的 `currentMatchRank` 不被更新

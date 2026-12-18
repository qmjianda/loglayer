# Spec Delta

## ADDED Requirements

### Requirement: 搜索导航乱序与搜索条件变化丢弃

连续触发搜索导航（F3/Shift+F3 或结果 rank 跳转）时，系统 SHALL 仅应用最新请求结果，较早请求的迟到响应 MUST 返回 -1 且不更新面板 `currentMatchRank`/`currentMatchIndex`；导航等待期间搜索词或搜索配置变化时，旧查询响应 MUST 被丢弃。

#### Scenario: 连续导航乱序返回

- **WHEN** 同一面板连续发起两次 `findNextSearchMatch`，第二次先返回 rank 2/index 20，第一次后返回 rank 5
- **THEN** 第二次请求返回 20 并写入 rank 2
- **AND** 第一次请求返回 -1，不覆盖 rank 2/index 20

#### Scenario: 等待期间修改搜索词

- **WHEN** 导航请求等待 `getNearestSearchRank` 返回期间用户把查询词从 ERROR 改为 WARN
- **THEN** 旧请求返回 -1
- **AND** 不再调用 `getSearchMatchIndex`，面板 rank 保持未导航状态

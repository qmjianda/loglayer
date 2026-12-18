# Spec Delta

## ADDED Requirements

### Requirement: 会话内修改搜索历史上限即时截断

用户在设置面板降低 `searchHistoryLimit` 时，`useSearchHistory` SHALL 在当前会话立即将已加载的 `searchHistory` 截断到新上限并写回存储，MUST NOT 保留超限条目直到下一次搜索；未超限时不产生额外重渲染或写入。

#### Scenario: 降低上限即时生效

- **WHEN** 已加载历史 8 条（上限 50），用户将设置上限改为 3
- **THEN** 组件重渲染后历史立即只剩前 3 条
- **AND** localStorage 中历史同步截断为 3 条

#### Scenario: 上限未超限

- **WHEN** 当前历史条数不超过设置上限
- **THEN** 保持同一列表引用，不额外写回存储

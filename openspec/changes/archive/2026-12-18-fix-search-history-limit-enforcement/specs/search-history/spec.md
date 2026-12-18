# Spec Delta

## ADDED Requirements

### Requirement: 搜索历史上限在加载与新增时生效

系统 SHALL 在加载搜索历史时按 `settings.searchHistoryLimit`（合法范围 1-200，缺省 50）截断历史并写回存储；用户修改该设置后，下一次新增搜索历史 MUST 立即按新上限截断，不得继续使用旧上限。

#### Scenario: 降低上限后重新加载

- **WHEN** 存储中有 8 条历史且设置为 `searchHistoryLimit=3`
- **THEN** 加载后的历史只保留最新格式规范化后的前 3 条
- **AND** 存储写回同样截断为 3 条

#### Scenario: 会话内修改上限后新增

- **WHEN** 初始上限 50 且已有 20 条历史，用户在设置中把上限改为 5，随后提交新搜索词
- **THEN** 历史立即截断为 5 条
- **AND** 新搜索词位于首位

#### Scenario: 非法上限回退默认

- **WHEN** `searchHistoryLimit` 为非数字等非法值
- **THEN** 回退默认上限 50，新增历史不被截断为空

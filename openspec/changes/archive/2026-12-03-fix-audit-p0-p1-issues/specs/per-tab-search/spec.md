# per-tab-search

## ADDED Requirements

### Requirement: 侧边栏搜索输入跟随活动面板

系统 SHALL 让侧边栏搜索输入随激活面板的搜索词同步；切换面板不得用旧输入覆盖目标面板的查询或重置其导航位置。

#### Scenario: 切换 tab 不串写查询

- **WHEN** 面板 A 搜索 `ERROR`，切到搜索 `WARN` 的面板 B
- **THEN** 侧边栏输入显示 `WARN`
- **AND** 面板 A 仍保存 `ERROR`，面板 B 仍保存 `WARN`

#### Scenario: 切回恢复

- **WHEN** 从面板 B 切回面板 A
- **THEN** 输入显示 `ERROR`，当前匹配位置保持

#### Scenario: 外部搜索同步

- **WHEN** 通过 find widget 或命令改变某面板搜索词
- **THEN** 侧边栏输入同步显示该词

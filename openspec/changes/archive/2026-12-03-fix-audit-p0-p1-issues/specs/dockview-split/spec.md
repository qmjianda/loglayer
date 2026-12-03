# dockview-split

## ADDED Requirements

### Requirement: 分屏激活面板同步

系统 SHALL 在任一分屏 group 被激活时同步 active panel，使侧边栏搜索、find widget、检查器与快捷键指向该 group 的当前面板。

#### Scenario: 激活右侧分屏

- **WHEN** 两个 group 均已有 active tab，用户点击右侧 group
- **THEN** activePanelId 更新为右侧面板
- **AND** 搜索输入显示右侧面板的查询

#### Scenario: 激活左侧分屏

- **WHEN** 用户从右侧切回左侧 group
- **THEN** 搜索与检查器恢复左侧面板状态

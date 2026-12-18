# Spec Delta

## ADDED Requirements

### Requirement: 搜索历史条目键盘可操作

搜索历史下拉中的条目 SHALL 具备按钮角色与键盘焦点，支持 Enter/Space 选中历史并回填查询；条目内删除按钮 SHALL 声明 `type="button"` 且其键盘/点击操作不得触发历史选择或搜索回调。

#### Scenario: 键盘选择搜索历史

- **WHEN** 搜索历史条目处于焦点且用户按下 Enter 或 Space
- **THEN** 输入框回填该历史查询并调用 `onSearch(query)`

#### Scenario: 删除历史不触发搜索

- **WHEN** 用户点击或键盘激活某历史条目的“删除该搜索历史”按钮
- **THEN** 该条目被移除
- **AND** `onSearch` 不被调用

# recent-and-tab-navigation Specification (Delta)

## ADDED Requirements

### Requirement: 标签关闭按钮始终可见

系统 SHALL 在每个已打开文件标签上显示可点击的关闭按钮，包括非激活标签；关闭按钮不得依赖 hover 或标签激活状态才可见，且不得改变标签的点击、拖拽与关闭语义。

#### Scenario: 多标签时关闭非激活标签

- **WHEN** 编辑器中同时存在两个以上标签，且某个标签处于非激活状态
- **THEN** 该非激活标签的关闭按钮保持可见
- **AND** 用户点击该按钮可关闭对应文件

#### Scenario: 关闭按钮不干扰标签切换

- **WHEN** 用户点击标签名称区域
- **THEN** 系统激活该标签，不触发关闭操作

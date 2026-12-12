# level-quick-filters Specification (Delta)

## MODIFIED Requirements

### Requirement: 当前过滤条件汇总条

系统 SHALL 在日志编辑器上方显示当前生效的过滤条件汇总：搜索过滤模式、已启用的数据过滤图层。每个条件 SHALL 可单独移除；汇总条区域 SHALL 保持固定高度，没有过滤条件时显示空态而不隐藏整个区域，新增或移除过滤条件不得导致标签栏或日志视图纵向位移。

#### Scenario: 显示搜索与图层过滤

- **WHEN** 搜索处于过滤模式且存在启用的 FILTER/LEVEL 图层
- **THEN** 编辑器上方显示搜索条件 chip 和对应图层 chip

#### Scenario: 移除单个条件

- **WHEN** 用户点击搜索 chip 的关闭按钮
- **THEN** 搜索从过滤模式切回高亮模式，但保留搜索词
- **WHEN** 用户点击图层 chip 的关闭按钮
- **THEN** 该图层被删除，其他过滤条件保留

#### Scenario: 点击图层 chip

- **WHEN** 用户点击某个图层 chip
- **THEN** 右侧检视面板选中并显示该图层配置

#### Scenario: 无过滤条件

- **WHEN** 没有搜索过滤且没有启用的数据过滤图层
- **THEN** 汇总条显示空态且不显示任何过滤 chip
- **AND** 汇总条区域仍占用固定高度

#### Scenario: 添加或移除过滤条件不导致布局位移

- **WHEN** 用户添加或移除一个过滤条件
- **THEN** 标签栏的纵向位置保持不变
- **AND** 日志视图的纵向起始位置保持不变

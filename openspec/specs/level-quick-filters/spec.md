# level-quick-filters Specification

## Purpose
让级别统计成为可直接操作的过滤器，并让用户始终看见当前生效的过滤条件。

## Requirements

### Requirement: 级别统计可点击过滤

系统 SHALL 把右侧摘要中的级别统计转为可操作控件：点击某等级切换该等级的快速过滤；支持多等级叠加；再次点击移除该等级。

#### Scenario: 点击 ERROR 只看错误

- **WHEN** 当前文件含 ERROR 统计且用户点击 ERROR 统计
- **THEN** 创建一个快速等级过滤，只保留 ERROR（以及后续点击加入的等级）
- **AND** 日志视图行数收敛到匹配等级的行
- **AND** 错误等级统计保持可点击的选中状态

#### Scenario: 多等级叠加

- **WHEN** 已启用 ERROR 快速过滤，用户再点击 WARN
- **THEN** 快速过滤等级变为 ERROR + WARN
- **AND** 再次点击 ERROR 后只保留 WARN

#### Scenario: 取消全部快速等级

- **WHEN** 用户移除最后一个快速等级
- **THEN** 快速等级图层被删除，视图恢复未按等级过滤的状态

### Requirement: 当前过滤条件汇总条

系统 SHALL 在日志编辑器上方显示当前生效的过滤条件汇总：搜索过滤模式、已启用的数据过滤图层。每个条件 SHALL 可单独移除；没有过滤条件时不显示汇总条。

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
- **THEN** 汇总条不占用编辑器垂直空间

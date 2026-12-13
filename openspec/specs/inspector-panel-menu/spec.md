# inspector-panel-menu Specification

## Purpose
TBD - created by archiving change inspector-panel-menu. Update Purpose after archive.

## Requirements

### Requirement: 添加图层菜单独立且可关闭

添加图层菜单 SHALL 由独立组件渲染，包含核心图层、扩展插件（存在时）与预设分组；点击菜单外部 MUST 关闭菜单，选择条目 MUST 触发对应回调并关闭。

#### Scenario: 打开与外部关闭

- **WHEN** 点击“添加图层”按钮
- **THEN** 菜单显示“核心图层”分组
- **AND** 点击菜单外区域后菜单关闭

#### Scenario: 选择图层

- **WHEN** 点击菜单中的内置图层或预设
- **THEN** 触发 `onAddLayer`/`onPresetApply`
- **AND** 菜单关闭

### Requirement: 预设命名浮层

保存预设 SHALL 使用独立浮层：输入非空名称确认后调用 `onSavePresetWithName` 并关闭；取消或 Escape 关闭且不提交；空名称时确认按钮禁用。

#### Scenario: 确认保存

- **WHEN** 输入名称并点击确认
- **THEN** 回调收到该名称
- **AND** 浮层关闭

#### Scenario: 取消

- **WHEN** 点击取消或按 Escape
- **THEN** 浮层关闭
- **AND** 不触发保存回调

### Requirement: 折叠区状态语义显式

`InspectorPanel` SHALL 使用 `expandedSections` 正向布尔表示展开状态；默认图层区展开、书签区折叠；点击标题 MUST 切换对应区域。

#### Scenario: 默认状态

- **WHEN** 首次渲染
- **THEN** 图层工具栏与列表可见
- **AND** 书签列表不可见

#### Scenario: 切换

- **WHEN** 点击“图层”标题
- **THEN** 图层内容折叠
- **AND** 再次点击恢复展开

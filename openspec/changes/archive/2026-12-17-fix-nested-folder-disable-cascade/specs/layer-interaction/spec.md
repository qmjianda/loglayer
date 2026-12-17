# Spec Delta

## ADDED Requirements

### Requirement: 嵌套文件夹启停递归级联

文件夹启用/禁用 SHALL 递归级联到任意深度的所有后代图层（嵌套子文件夹及其子层）；后端构建处理/渲染层实例与触发统计、watch 重算时 MUST 仅使用祖先链路全部启用的图层；过滤条件汇总条仅展示有效启用的过滤层。

#### Scenario: 关闭外层文件夹禁用所有后代

- **WHEN** 存在外层文件夹 → 内层文件夹 → 孙图层的嵌套结构，外层文件夹为启用状态
- **THEN** 用户关闭外层文件夹后，内层文件夹与孙图层的 enabled 均为 false
- **AND** 孙图层不再参与后端管线或前端渲染/过滤条展示

#### Scenario: 重新启用外层文件夹

- **WHEN** 关闭外层文件夹后再次启用
- **THEN** 内层文件夹与孙图层恢复 enabled 为 true

#### Scenario: 脏数据防御（祖先禁用、子层 enabled）

- **WHEN** 持久化/旧数据中存在祖先文件夹 disabled 而孙层 enabled=true
- **THEN** 后端不构建该孙层实例，不参与管线
- **AND** FilterBar 不展示该过滤层，前端渲染计划同样忽略

# Spec Delta

## ADDED Requirements

### Requirement: 计划缓存键忽略 UI 元数据并规范化配置键序

版本化内存结果复用的计划标识 MUST 仅由影响计划结果的功能字段构成：按图层顺序包含每层的 `type`、`enabled` 与 `config`，并递归排序配置对象键；MUST 忽略图层 `id`、`name`、`isCollapsed`、`isLocked`、`isSystemManaged`、`groupId` 等 UI 元数据。功能配置、图层顺序或启用状态变化 MUST 视为计划变化；UI 元数据变化 MUST 命中同一缓存条目并复用既有结果。

#### Scenario: 仅修改 UI 元数据命中缓存

- **WHEN** 同一源版本先以某功能图层配置执行 `ApplyView`，随后仅更改该图层的 id/名称/折叠/锁定/分组/系统托管标记再次执行 `ApplyView`
- **THEN** 第二次不重新计算计划，诊断 `cacheStats.pipeline` 的 `computed` 不增加且 `memory_hit` 增加 1

#### Scenario: 配置键序不同但语义相同

- **WHEN** 两个图层配置对象仅 JSON 键顺序（含嵌套对象）不同
- **THEN** 规范化图层键相同；启用状态、配置值或图层顺序不同则键不同

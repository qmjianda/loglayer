# preset-layer-compatibility Specification

## Purpose

registry 非空时，应用预设只加入 registry 中存在且非系统托管的图层，FOLDER 始终允许；registry 未加载时保持旧行为，跳过条目不影响同预设合法图层的合并/启用。

## Requirements

### Requirement: 预设应用过滤未知与系统托管图层

registry 非空时，`applyPreset` SHALL 只加入 registry 中存在且非 `is_system_managed` 的图层；FOLDER MUST 始终允许。registry 为空时 MUST 保持原有行为。跳过条目 MUST NOT 影响同预设中合法图层的合并/启用。

#### Scenario: 未知类型

- **WHEN** registry 不含 `REMOVED`，预设含该类型
- **THEN** 该图层不加入，其它合法图层正常加入

#### Scenario: 系统托管层

- **WHEN** 预设含 registry 标记 `is_system_managed=true` 的 BOOKMARK
- **THEN** 不加入

#### Scenario: FOLDER 与内置层

- **WHEN** 预设含 FOLDER 与 HIGHLIGHT
- **THEN** 两者正常加入，子图层挂到 FOLDER

#### Scenario: registry 未加载

- **WHEN** registry 为空对象
- **THEN** 保持旧行为，不因类型过滤跳过图层

# layer-menu-cleanup Specification

## Purpose

约定添加图层菜单隐藏系统托管图层（如 BOOKMARK）、补全内置图层图标与描述提示，并保证旧持久化数据中的系统图层安全兼容。

## Requirements

### Requirement: 添加菜单隐藏系统托管图层

图层注册表 SHALL 为每个类型提供 `is_system_managed` 布尔元数据；系统托管图层（如 BOOKMARK）MUST NOT 出现在 AddLayerMenu，且 `addLayer` MUST 拒绝创建系统托管类型。系统托管图层本身保留注册以兼容系统书签与旧持久化数据。

#### Scenario: 书签图层不出现在添加菜单

- **WHEN** 注册表中同时有 FILTER（非系统）与 BOOKMARK（`is_system_managed=true`）
- **THEN** 添加菜单 MUST 显示 FILTER 而 MUST NOT 显示“书签图层”

#### Scenario: 运行时防御

- **WHEN** 直接调用 `addLayer('BOOKMARK')` 且注册表标记其为系统托管
- **THEN** 当前文件图层列表 MUST 保持不变

#### Scenario: 旧数据兼容

- **WHEN** 旧预设或工作区已保存 BOOKMARK 图层
- **THEN** 加载/应用不得崩溃，仍可在图层列表移除

### Requirement: 图层图标与描述提示完整

AddLayerMenu 与 LayersPanel SHALL 为内置图层提供对应图标（含 JSON_FIELD 的 json、时间过滤层的 clock/history、ROWTINT、BOOKMARK）并具备简称；AddLayerMenu 菜单项 SHALL 以 `title` 展示图层描述。

#### Scenario: 图标不落回默认

- **WHEN** 渲染 JSON_FIELD 或 TIME_RANGE_FILTER 图层行
- **THEN** LayerPanel MUST 使用 json / clock 图标而非默认横线图标

#### Scenario: 菜单项悬停描述

- **WHEN** 渲染带 description 的内置图层菜单项
- **THEN** 按钮 `title` MUST 为对应 description

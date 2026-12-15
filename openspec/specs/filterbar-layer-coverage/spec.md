# filterbar-layer-coverage Specification

## Purpose

过滤条展示内置过滤/转换图层，以及后端 registry 中 `category` 为 `filtering` / `transform` 的插件图层；渲染类、未知类型、文件夹与禁用图层不展示，未加载 registry 时回退原内置列表。

## Requirements

### Requirement: 过滤条覆盖插件过滤与转换图层

`FilterBar` SHALL 展示所有已启用的内置过滤/转换图层，以及 registry 中 `category` 为 `filtering` 或 `transform` 的插件图层；`rendering` 类、未知类型、文件夹与禁用图层 MUST NOT 展示。未提供 registry 时 MUST 保持原内置列表行为。插件图层 MUST 支持选中配置与移除。

#### Scenario: 插件过滤图层

- **WHEN** 启用图层类型 `acme:filter`，registry 条目 `category="filtering"`
- **THEN** 过滤条显示该图层，可选中与移除

#### Scenario: 插件转换图层

- **WHEN** 启用图层类型 `acme:transform`，registry 条目 `category="transform"`
- **THEN** 过滤条显示该图层

#### Scenario: 插件渲染图层

- **WHEN** 启用图层类型 `acme:highlight`，registry 条目 `category="rendering"`
- **THEN** 过滤条不显示

#### Scenario: registry 未加载

- **WHEN** 未传入 registry 且图层类型不在内置列表
- **THEN** 不显示，内置图层行为不变

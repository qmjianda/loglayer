# layer-config-validation-feedback Delta

## ADDED Requirements

### Requirement: 数值配置校验拒绝溢出为非有限值的文本

`getLayerConfigIssues` 对 `JSON_FIELD`/`JSON_FIELD_HIGHLIGHT` 的 `gt`/`lt` 数值阈值与 `RELATIVE_TIME_FILTER.value` 的校验 MUST 拒绝解析后为非有限数（`NaN`/`±Infinity`，包括 `1e999`、`-1e999`、`1e309` 等溢出科学计数法）的文本，并分别返回「大于/小于需要有效数值」/「时间数值需为正数」提示；合法有限十进制与科学计数法（如 `1e2`、`12.5`、`-1e2`）不得误报。

#### Scenario: 溢出科学计数法提示无效

- **WHEN** `JSON_FIELD` 配置 `{field:"v", operator:"lt", value:"1e999"}` 或 `RELATIVE_TIME_FILTER` 配置 `{value:"1e999"}`
- **THEN** 前者返回「大于/小于需要有效数值」，后者返回「时间数值需为正数」
- **AND** 前端高亮渲染器同样不把该阈值视为有效比较值

#### Scenario: 有限数值不误报

- **WHEN** `JSON_FIELD` `gt` 阈值为 `1e2` 或 `12.5`，或 `RELATIVE_TIME_FILTER` `value` 为 `1e2`
- **THEN** `getLayerConfigIssues` 返回空提示列表

# layer-config-validation-feedback Specification

## Purpose

集中校验内置图层配置（空必填项、非法正则、JSON 字段/数值、时间格式、相对时间、范围倒置、等级空选），并在图层行显示警告徽标、在选中图层配置区显示可读提示面板，避免静默 no-op。

## Requirements

### Requirement: 前端校验内置图层配置并给出可读提示

系统 SHALL 提供 `getLayerConfigIssues(type, config)` 校验内置图层配置，返回中文提示列表（无问题时为空数组，未知/插件图层不误报）。校验最少覆盖：FILTER/TRANSFORM/HIGHLIGHT/ROWTINT 的空必填项与正则模式非法；JSON_FIELD/JSON_FIELD_HIGHLIGHT 的字段缺失、非 exists 匹配值缺失、未知运算符、正则非法、gt/lt 非数值；TIME_RANGE 时间正则缺失/非法；TIME_RANGE_FILTER 非空时间边界格式非法；RELATIVE_TIME_FILTER 数值非正或单位非法；RANGE 行号非正整数或起点大于终点；LEVEL 选择空数组。空/缺失配置按图层 schema 默认值安全处理。

#### Scenario: 正则配置非法

- **WHEN** HIGHLIGHT 配置 `{query: "[", regex: true}`
- **THEN** 返回包含“正则表达式无效”的提示
- **WHEN** `regex` 为 false
- **THEN** 方括号按字面量处理，不返回该提示

#### Scenario: JSON 字段配置不完整

- **WHEN** JSON_FIELD 配置 `{operator: "equals", value: ""}`
- **THEN** 返回字段缺失与匹配值缺失提示
- **WHEN** 配置 `{field: "level", operator: "exists"}`
- **THEN** 无提示
- **WHEN** 配置 `{field: "duration", operator: "gt", value: "abc"}`
- **THEN** 返回“大于/小于需要有效数值”

#### Scenario: 时间/相对时间/范围/等级

- **WHEN** TIME_RANGE_FILTER 的 `start_time` 为 `"not-a-date"`
- **THEN** 返回开始时间格式无效提示
- **WHEN** RELATIVE_TIME_FILTER 数值为 `0`，或 RANGE 起点 `10` 终点 `5`，或 LEVEL `levels=[]`
- **THEN** 分别返回对应提示

### Requirement: 图层行与配置表单展示配置提示

`LayersPanel` SHALL 为存在配置提示的非文件夹图层显示警告徽标（`title`/`aria-label` 包含全部提示）；合法配置 MUST NOT 显示徽标。`InspectorPanel` SHALL 在选中图层存在配置提示时，于配置表单区域显示 `role="status"` 的提示面板并列出全部提示；无提示时不显示。

#### Scenario: 图层行警告徽标

- **WHEN** 渲染配置非法（如 `regex: true` 且 `query: "["`）的高亮图层
- **THEN** 图层行显示警告徽标且 `title` 包含“正则表达式无效”
- **WHEN** 配置合法
- **THEN** 不显示警告徽标

#### Scenario: 配置表单提示面板

- **WHEN** 选中配置非法的图层
- **THEN** 配置区出现 `role="status"` 提示面板并包含对应提示文本
- **WHEN** 选中配置合法的图层
- **THEN** 不渲染该提示面板

### Requirement: 数值配置校验拒绝溢出为非有限值的文本

`getLayerConfigIssues` 对 `JSON_FIELD`/`JSON_FIELD_HIGHLIGHT` 的 `gt`/`lt` 数值阈值与 `RELATIVE_TIME_FILTER.value` 的校验 MUST 拒绝解析后为非有限数（`NaN`/`±Infinity`，包括 `1e999`、`-1e999`、`1e309` 等溢出科学计数法）的文本，并分别返回「大于/小于需要有效数值」/「时间数值需为正数」提示；合法有限十进制与科学计数法（如 `1e2`、`12.5`、`-1e2`）不得误报。

#### Scenario: 溢出科学计数法提示无效

- **WHEN** `JSON_FIELD` 配置 `{field:"v", operator:"lt", value:"1e999"}` 或 `RELATIVE_TIME_FILTER` 配置 `{value:"1e999"}`
- **THEN** 前者返回「大于/小于需要有效数值」，后者返回「时间数值需为正数」
- **AND** 前端高亮渲染器同样不把该阈值视为有效比较值

#### Scenario: 有限数值不误报

- **WHEN** `JSON_FIELD` `gt` 阈值为 `1e2` 或 `12.5`，或 `RELATIVE_TIME_FILTER` `value` 为 `1e2`
- **THEN** `getLayerConfigIssues` 返回空提示列表

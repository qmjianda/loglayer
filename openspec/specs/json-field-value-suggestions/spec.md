# json-field-value-suggestions Specification

## Purpose

为 JSON Lines 采样字段提供最多 5 个高频候选值（Top-N，受限长度与标量类型），随文件元数据下发并在右侧字段入口展开后一键生成 equals 过滤图层。

## Requirements

### Requirement: JSON 字段候选值采样

JSON Lines 采样 SHALL 在已采样的非空行与字段路径内，为每个字段路径返回最多 5 个高频标量值（按出现频次降序、频次相同按值字典序）；值 MUST 格式化为展示字符串（字符串原值、数字 `str`、布尔 `true`/`false`、null `null`），并跳过空字符串、超过 80 字符的字符串以及对象/数组值。

#### Scenario: Top-N 与频次顺序

- **WHEN** 采样行中 `level` 出现 `ERROR` 3 次、`INFO` 2 次
- **THEN** `field_values["level"]` 以 `ERROR` 开头并包含 `INFO`

#### Scenario: 标量格式化与跳过

- **WHEN** 字段值为 `true`、`null`、数字、对象/数组、空字符串或 81 字符字符串
- **THEN** 仅布尔/null/数字/合法长度字符串进入候选值，对象/数组/空/超长值被跳过

#### Scenario: 上限与非 JSON

- **WHEN** 单字段出现超过 5 个不同候选值
- **THEN** 最多返回 5 个
- **AND** 非 JSON Lines 文件 `field_values` 为空字典

### Requirement: 候选值元数据下发

会话 SHALL 保存 `json_field_values` 并随 `fileLoaded` 与 `/api/file_info` 以 `jsonFieldValues` 下发；编码切换、文件替换/截断重检元数据时 MUST 同步更新，非 JSON 时清空为 `{}`。

#### Scenario: 文件信息返回候选值

- **WHEN** 打开 JSON Lines 文件并请求 `/api/file_info`
- **THEN** 响应包含 `jsonFieldValues`，键属于 `jsonFieldPaths` 且值为字符串数组

#### Scenario: 纯文本文件清空

- **WHEN** 文件不是 JSON Lines
- **THEN** `jsonFieldValues` 为 `{}`

### Requirement: 字段候选值一键 equals 过滤

`InspectorJsonFields` SHALL 在提供 `fieldValues` 且字段候选值非空、并提供 `onSelectFieldValue` 时展示展开按钮；展开后显示候选值按钮，点击值 MUST 调用 `onSelectFieldValue(path, value)` 且不触发字段过滤/高亮回调。`InspectorPanel` MUST 以 `JSON_FIELD` 图层 `{field, operator: "equals", value}` 响应；未提供候选值或回调时 MUST NOT 渲染展开按钮。

#### Scenario: 展开并点击候选值

- **WHEN** 字段 `level` 的候选值为 `["ERROR", "INFO"]`，展开后点击 `ERROR`
- **THEN** `onSelectFieldValue("level", "ERROR")` 被调用
- **AND** 面板生成 `JSON_FIELD` 图层配置 `{field: "level", operator: "equals", value: "ERROR"}`

#### Scenario: 无候选值隐藏入口

- **WHEN** 字段无候选值或未提供 `onSelectFieldValue`
- **THEN** 不显示候选值展开按钮且不影响原过滤/高亮按钮

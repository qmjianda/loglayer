# json-field-highlight Specification

## Purpose

提供按 JSON 字段条件给可见日志行着色的渲染图层：支持嵌套路径、数组下标与数值比较，保留上下文的同时突出慢请求/错误状态等异常行。

## Requirements

### Requirement: JSON 字段高亮图层注册

系统 SHALL 注册内置渲染图层 `JSON_FIELD_HIGHLIGHT`（显示名“JSON 字段高亮”，category=rendering，engine=frontend，icon=json），schema 提供 `field`、`operator`（equals/contains/regex/exists/gt/lt，默认 equals）、`value`、`ignoreCase`、`color`（默认 `#ef4444`）、`opacity`（默认 20，5–50），并可通过 AddLayerMenu 添加。

#### Scenario: 注册元数据

- **WHEN** 查询图层注册表
- **THEN** 存在 `JSON_FIELD_HIGHLIGHT`，其 category 为 rendering、engine 为 frontend、is_system_managed 为 false
- **AND** schema 包含 field/operator/value/ignoreCase/color/opacity 且默认值正确

### Requirement: 字段条件匹配语义与 JSON 字段过滤一致

JSON 字段高亮渲染器 SHALL 解析单行 JSON 对象（非对象/非法 JSON 不匹配）并按点路径与数组下标取值；支持 equals/contains/regex/exists/gt/lt；`ignoreCase` 仅影响 equals/contains 的字符串比较；gt/lt 仅对数值生效且严格比较；缺失字段、类型不符、配置非法或未填完整时不匹配且不抛错。

#### Scenario: 嵌套字段与数组下标

- **WHEN** 行内容为 `{"items":[{"id":1},{"id":2}]}` 且配置 `field="items.1.id"`、`operator="gt"`、`value="1"`
- **THEN** 该行匹配并输出行背景样式
- **AND** 配置 `field="items.0.id"` 时同一行不匹配

#### Scenario: 数值阈值

- **WHEN** 配置 `field="duration_ms"`、`operator="gt"`、`value="500"`
- **THEN** `{"duration_ms":1200}` 匹配，`{"duration_ms":500}` 不匹配，`{"duration_ms":"1200"}` 不匹配

#### Scenario: 字符串与存在判断

- **WHEN** 配置 `contains` + `ignoreCase=true` 或 `exists`
- **THEN** 字符串值按忽略大小写包含匹配；exists 仅要求字段存在
- **AND** `equals` 支持字符串（忽略大小写可配）、布尔、null 与数值的文本比较

#### Scenario: 非法配置与非 JSON 行

- **WHEN** 字段为空、运算符未知、value 缺失、正则非法、gt/lt 数值非法，或行不是 JSON 对象
- **THEN** 渲染器返回空 segments 且无 rowStyle，不抛错

### Requirement: 仅可见行行样式渲染与缓存复用

JSON 字段高亮渲染器 SHALL 只输出整行 `rowStyle.backgroundColor`（hex 颜色按 opacity 转为 rgba，默认 opacity=20，非 hex 保留原色），不产出 segments；命中/未命中结果经 renderLayers 缓存，相同内容与配置签名不重复解析 JSON。

#### Scenario: 行背景样式

- **WHEN** 命中配置 `color="#ff0000"`、`opacity=40`
- **THEN** 返回 `segments: []` 且 `rowStyle.backgroundColor="rgba(255, 0, 0, 0.4)"`
- **AND** 未提供 opacity 时默认 `rgba(..., 0.2)`

#### Scenario: 缓存复用

- **WHEN** 使用相同内容与配置签名连续调用 renderLayers 两次
- **THEN** 第二次 MUST 命中缓存，不再调用 JSON.parse

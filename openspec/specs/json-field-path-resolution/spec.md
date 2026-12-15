# json-field-path-resolution Specification

## Purpose

JSON 字段路径在每一层优先匹配剩余路径的最长字面前缀，支持键名本身含点号（如 `k8s.pod`）、嵌套字面键与数组下标；同一路径字面键优先，采样跳过空键，前后端解析语义一致。

## Requirements

### Requirement: JSON 字段路径支持字面点号键

字段路径解析 SHALL 在每一层优先匹配“剩余路径的最长字面前缀”作为当前对象的键；只有不存在字面键时才按点段进入嵌套对象。数组下标 MUST 继续按数字段访问。若同一路径同时匹配嵌套结构与字面键，字面键优先。采样 MUST 跳过空键，避免生成空路径。

#### Scenario: 顶层字面点号键

- **WHEN** 行内容为 `{"k8s.pod":"api-1"}`
- **THEN** 路径 `k8s.pod` 解析为 `api-1`，过滤/高亮 equals 可命中

#### Scenario: 嵌套字面键与多层字面键

- **WHEN** 行内容为 `{"nested":{"a.b":2}}` 或 `{"a.b":{"c":1}}`
- **THEN** 路径 `nested.a.b` 与 `a.b.c` 均可解析

#### Scenario: 字面键优先

- **WHEN** 行内容为 `{"a":{"b":1},"a.b":2}`，路径为 `a.b`
- **THEN** 解析结果为字面键值 `2`

#### Scenario: 数组下标与字面键组合

- **WHEN** 行内容为 `{"items":[{"k8s.pod":"x"}]}`
- **THEN** 路径 `items.0.k8s.pod` 解析为 `x`

#### Scenario: 采样跳过空键

- **WHEN** 行内容包含 `""` 键
- **THEN** 字段路径列表不包含空字符串

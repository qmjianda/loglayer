# Spec Delta

## ADDED Requirements

### Requirement: 搜索同步 payload 类型校验与失败原子性

`sync_layers`/`sync_all` 的 `search_json` SHALL 接受空字符串、JSON `null` 或 JSON 对象；对象中 `query` 若存在 MUST 为字符串，`regex`/`caseSensitive`/`wholeWord` 若存在 MUST 为布尔值，`mode` 若存在 MUST 为 `highlight` 或 `filter`。非对象类型、字段类型错误或非法 JSON MUST 返回 False，并在提交前失败，保持会话原有 `layers`、`search_config` 与图层实例不变。

#### Scenario: 非对象 search_json 被拒绝

- **WHEN** 向 `sync_layers` 传入 `"abc"`、`[]`、`[1]`、`123`、`true` 或畸形 JSON 作为 `search_json`
- **THEN** 调用返回 False
- **AND** 会话原有搜索配置、图层配置与实例保持不变

#### Scenario: 字段类型错误被拒绝

- **WHEN** 传入 `{"query": 123}`、`{"query": "ERROR", "regex": "yes"}`、`{"query": "ERROR", "mode": "bogus"}` 等 search_json
- **THEN** 调用返回 False 且不污染会话状态

#### Scenario: 合法搜索 payload 兼容

- **WHEN** 传入空字符串、`null`、`{}` 或含字符串 query、布尔开关与 `highlight`/`filter` 模式的合法对象
- **THEN** 同步按原语义成功

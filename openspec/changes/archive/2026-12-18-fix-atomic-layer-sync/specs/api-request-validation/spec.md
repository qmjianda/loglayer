# Spec Delta

## ADDED Requirements

### Requirement: 图层同步 payload 校验与失败原子性

`sync_layers` 与 `sync_decorations` SHALL 拒绝非 JSON 数组、非对象条目或缺少非空 `type` 的 `layers_json` 并返回失败；校验或实例构建失败时 MUST 保持原会话 `layers`、`search_config` 与图层实例不变，不得部分提交。系统托管图层合并 MUST 对非字典旧条目安全跳过。

#### Scenario: 非数组 payload

- **WHEN** 前端向 `sync_layers` 或 `sync_decorations` 传入 `{}` 或 `null`
- **THEN** 调用返回 False
- **AND** 会话原有图层与实例保持不变

#### Scenario: 缺 type 图层条目

- **WHEN** `layers_json` 为 `[{"id":"bad","enabled":true,"config":{}}]`
- **THEN** 调用返回 False
- **AND** 会话原有图层配置与实例不被覆盖或清空

#### Scenario: 合法 payload 兼容

- **WHEN** 传入合法的图层数组（含未知 type 字符串）
- **THEN** 同步按原语义成功，未知 type 被安全忽略

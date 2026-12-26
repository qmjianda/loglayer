# Spec Delta

## ADDED Requirements

### Requirement: 自定义 TIME_RANGE 格式严格匹配且边界全有或全无

`TIME_RANGE` 图层的 `format` MUST 严格按指定 Python strptime 格式解析正则捕获的时间戳与起止边界：格式不匹配的时间戳 MUST 被排除，不得自动追加小数秒/时区候选，也不得在指定格式失败后回退到通用自动解析。格式中 `%z` MUST 接受 `Z` 与常见偏移，`%f` MUST 按小数秒语义解析。当起止边界中任一边界已填写但无法按格式解析时，图层 MUST 整体 no-op（保留所有行），不得只按另一个有效边界裁剪。

#### Scenario: 自定义格式拒绝分隔符与未声明小数秒

- **WHEN** `TIME_RANGE` 配置 `format="%Y-%m-%d %H:%M:%S"`、`start="2024-01-15 10:00:00"`，日志含标准空格时间、`T` 分隔 ISO 时间与 `.500` 小数秒时间
- **THEN** 仅标准空格时间行可见，另外两行因不匹配指定格式被排除

#### Scenario: 任一边界无效整体 no-op

- **WHEN** `start` 为合法时间而 `end` 为 `"not-a-timestamp"`
- **THEN** 图层不产生过滤效果，所有日志行保持可见

#### Scenario: 显式小数与 %z 语义

- **WHEN** 自定义格式为 `%Y-%m-%d %H:%M:%S,%f` 或 `%Y-%m-%dT%H:%M:%S%z`
- **THEN** 逗号小数按真实小数秒解析（`.500` = 500ms），`Z` 时区解析为 UTC

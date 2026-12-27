# Spec Delta

## ADDED Requirements

### Requirement: 相对时间大数值越界配置安全 no-op 不 panic

`RELATIVE_TIME_FILTER` 的 `value`/`unit` 换算毫秒后，即使仍在 i64 毫秒范围内，若 `base - duration` 超出 chrono `NaiveDateTime` 可表示日期范围（如 `unit=days, value=100000000`），MUST 按越界配置整体 no-op（不设置 cutoff、保留所有行、不改变其他图层），MUST NOT panic 或抛出未处理异常；`anchor` 为 `now` 与 `latest` 均适用。

#### Scenario: 极端 days 值在 now 锚点不 panic

- **WHEN** 配置 `{unit:"days", value:"100000000", anchor:"now"}`
- **THEN** `compute_plan` 返回 `Ok` 并保留所有日志行
- **AND** 不触发 `NaiveDateTime - TimeDelta overflowed` panic

#### Scenario: 极端 days 值在 latest 锚点同样 no-op

- **WHEN** 配置 `{unit:"days", value:"100000000", anchor:"latest"}` 且文件含有效时间戳行
- **THEN** 所有日志行保持可见，不 panic

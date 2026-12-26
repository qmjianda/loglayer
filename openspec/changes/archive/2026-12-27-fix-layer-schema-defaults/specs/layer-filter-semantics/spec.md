# Spec Delta

## ADDED Requirements

### Requirement: 内置图层缺失配置键使用 schema 默认值

当 `LEVEL` 图层配置缺少 `levels` 键时 MUST 默认使用全部内置等级（`INFO/WARN/ERROR/DEBUG/TRACE/FATAL`），仅当显式提供空数组时隐藏全部行；当 `TIME_RANGE` 配置缺少 `pattern`/`format` 键时 MUST 分别使用默认时间正则 `^(\d{4}-\d{2}-\d{2}\s+\d{2}:\d{2}:\d{2})` 与默认格式 `%Y-%m-%d %H:%M:%S`，显式空串仍表示未启用（no-op），与旧 Component 缺省绑定语义一致。

#### Scenario: TIME_RANGE 仅配置 start

- **WHEN** `TIME_RANGE` 配置为 `{"start":"2025-01-01 00:00:00"}`（未提供 pattern/format）
- **THEN** 按默认正则/格式过滤，2025 年之前行被排除，范围内行保留

#### Scenario: LEVEL 缺省与显式空数组

- **WHEN** `LEVEL` 配置为 `{}`
- **THEN** 含任一内置等级的行可见，无等级文本行不可见
- **WHEN** `LEVEL` 配置为 `{"levels": []}`
- **THEN** 所有行均不可见

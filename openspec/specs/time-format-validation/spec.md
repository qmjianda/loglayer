# time-format-validation Specification

## Purpose

当自定义时间范围图层配置了时间正则时，前端校验 `format`：显式空串提示未填写，未知 `%` 指令或末尾孤立 `%` 提示格式无效；Python strptime 常用指令与 `%%` 视为合法，未提供 format 或无 pattern 时不误报。

## Requirements

### Requirement: 自定义时间图层格式校验

当 `TIME_RANGE` 配置存在 `pattern` 时，前端 SHALL 校验 `format`：显式空串返回“未填写时间格式”；包含未知 `%` 指令或末尾孤立 `%` 返回“时间格式无效”；Python strptime 常用指令与 `%%` MUST 视为合法。未提供 format（使用 schema 默认值）以及 pattern 缺失时 MUST NOT 误报。

#### Scenario: 合法格式

- **WHEN** format 为 `%Y-%m-%d %H:%M:%S`、`%Y-%m-%dT%H:%M:%S.%f%z` 或 `%%Y`
- **THEN** 不返回格式提示

#### Scenario: 非法格式

- **WHEN** format 为 `%Q` 或 `%Y-%m-%d %`
- **THEN** 返回“时间格式无效”

#### Scenario: 空格式

- **WHEN** 显式设置 format 为空字符串
- **THEN** 返回“未填写时间格式”

#### Scenario: 无 pattern

- **WHEN** 配置只有非法 format、没有 pattern
- **THEN** 不返回时间格式提示

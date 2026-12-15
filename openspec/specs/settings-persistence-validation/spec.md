# settings-persistence-validation Specification

## Purpose

应用设置从 localStorage 读取时逐字段规范化：只接受合法主题枚举、boolean 与有限数值，数值按 UI 范围夹取；非法 JSON、非对象、类型错误或缺失字段回退默认值，合法字段保留。

## Requirements

### Requirement: 应用设置读取必须逐字段规范化

`useSettings` 读取 localStorage 时 SHALL 把结果视为 unknown：仅接受合法主题枚举、boolean 与有限数值；数值 MUST 按 UI 范围夹取（字体 10-24、行高 14-40、搜索历史 10-200、缓存 128-16384）。非法 JSON、非对象载荷、字段类型错误或缺失字段 MUST 回退默认值。合法字段 MUST 保留。

#### Scenario: 非法 JSON

- **WHEN** localStorage `loglayer_settings` 为 `{bad`
- **THEN** 使用默认设置，不抛异常

#### Scenario: 字段类型错误

- **WHEN** 保存的 theme 为 `neon`、fontSize 为 `"big"`、showLineNumbers 为 `"false"`
- **THEN** theme 回退 dark、fontSize 回退 12、showLineNumbers 回退 true

#### Scenario: 数值越界

- **WHEN** fontSize=999、lineHeight=0、searchHistoryLimit=9999、cacheSizeMB=1
- **THEN** 分别夹取为 24、14、200、128

#### Scenario: 合法部分设置

- **WHEN** 保存 `{"theme":"light","fontSize":16,"showLineNumbers":false}`
- **THEN** 保留这些值，其余字段使用默认值

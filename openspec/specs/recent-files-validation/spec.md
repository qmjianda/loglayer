# recent-files-validation Specification

## Purpose

最近文件列表读取时只接受 path/name 非空字符串，trim 后按 path 去重并保留第一条；`lastOpened` 仅接受有限正数，否则归 0；非数组/非对象条目丢弃，最多保留 12 条。

## Requirements

### Requirement: 最近文件读取规范化

`useRecentFiles` 读取 localStorage 时 SHALL 只接受 path/name 非空字符串的条目；按 path 去重并保留数组中最新的第一条；`lastOpened` 仅接受有限正数，否则归 0。非数组/非对象/Max 12 条之外的条目 MUST 被丢弃。

#### Scenario: 重复与空条目

- **WHEN** 存储包含重复 path、空 path、空 name 与非对象条目
- **THEN** 只保留每个 path 的第一条合法记录

#### Scenario: 非法 lastOpened

- **WHEN** lastOpened 为 `"bad"` 或缺失
- **THEN** 归一为 0，不影响其余字段

#### Scenario: 非数组

- **WHEN** 存储值为对象或字符串
- **THEN** 最近文件列表为空

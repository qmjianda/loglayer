# replace-layer-filtering Specification

## Purpose

约定替换图层（TRANSFORM）遵循搜索开关的匹配语义与 `$1`/`${1}` 捕获引用语法，确保脱敏与规范化结果符合界面说明。

## Requirements

### Requirement: 替换图层遵循搜索开关

替换图层 SHALL 按配置的搜索开关执行匹配：`regex` 为 false 时按字面量匹配，`caseSensitive` 为 false 时忽略大小写，`wholeWord` 为 true 时仅匹配完整词。

#### Scenario: 默认字面量匹配

- **WHEN** 替换图层配置 `find="a.b"` 且未开启正则（`regex=false`）
- **THEN** 仅替换字面量 `a.b`，不得匹配 `axb`

#### Scenario: 忽略大小写与区分大小写

- **WHEN** 配置 `find="foo"` 且 `caseSensitive=false`
- **THEN** `FOO` 与 `foo` 均被替换
- **AND** 当 `caseSensitive=true` 时仅替换大小写完全一致的匹配

#### Scenario: 整词匹配

- **WHEN** 配置 `find="cat"` 且 `wholeWord=true`
- **THEN** `cat` 被替换而 `scatter` 中的子串不匹配
- **AND** 当 `wholeWord=false` 时子串照常匹配

#### Scenario: 非法正则与空配置安全回退

- **WHEN** `regex=true` 且 `find` 为非法正则，或 `find` 为空
- **THEN** 返回原行内容且不抛错

### Requirement: 替换串支持捕获引用

替换串 SHALL 支持 `$1`、`${1}`、`$0` 引用捕获组与 `$$` 表示字面 `$`，并兼容 Python `\1`/`\g<1>` 写法。

#### Scenario: 数字与花括号引用

- **WHEN** `regex=true`、`find="id=(\\d+)"`、`replace="uid=$1"`
- **THEN** `id=42 ok` 被替换为 `uid=42 ok`

#### Scenario: 字面美元符号

- **WHEN** 替换串使用 `$$` 与 `$$$1`
- **THEN** `$$` 输出单个 `$`，`$$$1` 输出 `$` 加第一个捕获组

#### Scenario: 非法替换引用

- **WHEN** 替换串引用了不存在的捕获组
- **THEN** 返回原行内容且不抛错

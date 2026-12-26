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

### Requirement: TRANSFORM 搜索开关与捕获引用兼容

TRANSFORM/REPLACE 图层 MUST 读取标准搜索配置键 `regex`（默认 false）、`caseSensitive`（默认 false，即默认忽略大小写）、`wholeWord`（默认 false，整词边界）；替换串 MUST 支持 `$1`、`${1}`、`$0` 整匹配、`$$` 字面 `$` 以及 Python 风格的 `\\1`/`\\g<1>`/`\\\\`。`find` 为空、正则非法或替换引用了不存在的捕获组时，该变换 MUST 原样返回内容且不抛错（不把非法引用替换为空串）；展示/导出变换必须与可见性判定使用同一编译语义。

#### Scenario: 默认字面量匹配

- **WHEN** `find="a.b"` 且 `regex=false`
- **THEN** 仅字面量 `a.b` 被替换，`axb` 不匹配

#### Scenario: 大小写与整词开关

- **WHEN** `find="foo"` 默认（caseSensitive=false）时替换 `FOO foo`
- **THEN** 输出 `X X`
- **WHEN** 显式 `caseSensitive=true` 时替换 `FOO foo`
- **THEN** 输出 `FOO X`
- **WHEN** `find="cat"`、`wholeWord=true` 时替换 `cat scatter`
- **THEN** 输出 `X scatter`

#### Scenario: 数字/花括号/整匹配与字面美元

- **WHEN** `regex=true`、`find="id=(\\d+)"`、`replace="uid=$1"` 替换 `id=42 ok`
- **THEN** 输出 `uid=42 ok`
- **WHEN** `replace="${2}:$0"` 替换 `key=7`
- **THEN** 输出 `7:key=7`
- **WHEN** `replace="$$$1"` 替换 `id=42`
- **THEN** 输出 `$42`

#### Scenario: Python 反斜杠引用

- **WHEN** `regex=true`、`find="(\\d+)"`、`replace="<\\g<1>>"` 替换 `v12`
- **THEN** 输出 `v<12>`

#### Scenario: 非法配置安全回退

- **WHEN** `find` 为空、`regex=true` 但正则为 `[`、或 `replace="$9"` 但仅存在 1 个捕获组
- **THEN** 行内容原样返回且不抛错

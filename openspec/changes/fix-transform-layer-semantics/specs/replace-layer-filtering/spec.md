# Spec Delta

## ADDED Requirements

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

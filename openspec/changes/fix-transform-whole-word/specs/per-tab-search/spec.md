# Spec Delta

## ADDED Requirements

### Requirement: TRANSFORM 整词替换使用统一 Unicode 词边界

`TRANSFORM`/`REPLACE` 图层在 `wholeWord=true` 时 MUST 以匹配区间前后字符是否为 `is_word_char`（Unicode 字母数字或 `_`）判断边界，前后均非词字符才替换；MUST NOT 使用 `\\b` 包裹正则导致首尾非词字符模式漏替换或词内片段误替换。边界合法时替换模板 MUST 继续按捕获组/转义语义展开；CJK 相邻与全角标点边界 MUST 与搜索/FILTER/HIGHLIGHT 语义一致。

#### Scenario: 首尾非词字符整词替换

- **WHEN** 配置 `find=".log"`、`wholeWord=true`，内容为 `a .log file`
- **THEN** 替换为 `a X file`；内容 `foo.log` 中匹配紧邻词字符 `o`，不得替换
- **AND** `find="ERROR!"` 对 `say ERROR! now` 替换为 `say X now`，对 `ERROR!MORE` 不替换

#### Scenario: CJK 与全角标点边界及捕获组

- **WHEN** `find="ERROR"`、`wholeWord=true` 作用于 `发生ERROR报错` 与 `，ERROR！`
- **THEN** 前者不替换、后者替换为 `，X！`（全角标点为非词字符）
- **AND** `find="id=(\\d+)"`、`regex=true`、`replace="uid=$1"`、`wholeWord=true` 对 `id=42 ok` 替换为 `uid=42 ok`

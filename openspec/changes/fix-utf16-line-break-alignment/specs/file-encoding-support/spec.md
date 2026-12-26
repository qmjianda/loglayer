# Spec Delta

## ADDED Requirements

### Requirement: UTF-16 行分隔符按码元对齐切分

`LineIndex`/`RawLineIter` 对 UTF-16 LE/BE 的两字节行分隔符 MUST 仅在码元对齐（相对文件起点的偶数偏移）位置识别；相邻码元高低字节拼出的伪换行序列 MUST NOT 被当作行分隔符。合法 UTF-16 日志的行数、原始行字节与解码文本 MUST 与同内容 UTF-8 文件一致。

#### Scenario: UTF-16BE 跨码元伪换行不切行

- **WHEN** UTF-16BE 内容为 `一`（`4E 00`）+ `U+0A10`（`0A 10`）+ 换行 + `ok` + 换行
- **THEN** 行数为 2
- **AND** 第 0 行解码文本为 `一\u{0A10}`，第 1 行为 `ok`

#### Scenario: UTF-16LE 跨码元伪换行不切行

- **WHEN** UTF-16LE 内容为 `U+0A10`（`10 0A`）+ `一`（`00 4E`）+ 换行 + `ok` + 换行
- **THEN** 行数为 2，第 0 行解码文本为 `\u{0A10}一`，第 1 行为 `ok`
- **AND** 两行原始字节长度均为 4

# search-query-correctness Delta

## ADDED Requirements

### Requirement: CRLF 物理行匹配前移除行尾 CR

系统 SHALL 在所有物理行匹配与行内容输出路径中，与显示/导出保持同一行内容语义：对按 `\n`（或 UTF-16 码元换行）切分后残留在行尾的 CR（单字节编码 `\r`、UTF-16 LE `\r\0`、UTF-16 BE `\0\r`）MUST 在匹配、过滤、统计与返回内容前移除。正则 `$` 锚定不得被行尾 CR 阻断，行尾 CR 不得作为可匹配的行内容；单文件搜索、FILTER/TRANSFORM 后置过滤、图层统计与工作区搜索 MUST 结果一致。

#### Scenario: CRLF 日志正则锚定命中

- **WHEN** 文件行以 CRLF 结尾（内容含 `ERROR alpha`），用户以正则 `ERROR alpha$` 或 FILTER 图层正则 `^ERROR alpha$` 检索
- **THEN** 单文件搜索与 FILTER 均命中该行，匹配计数与行内高亮一致
- **AND** 以 `\r` 作为字面量或正则查询时不命中任何 CRLF 行

#### Scenario: UTF-16 CRLF 同样移除行尾 CR 码元

- **WHEN** UTF-16 LE/BE 日志以 CRLF 分行，用户以正则 `ERROR alpha$` 搜索
- **THEN** 匹配该行，行内容不包含行尾 CR

#### Scenario: 工作区搜索与统计遵循同一行内容语义

- **WHEN** 工作区日志以 CRLF 分行，用户以正则 `^ERROR timeout$` 或字面量 `timeout` 搜索工作区，或计算 HIGHLIGHT/FILTER 图层统计
- **THEN** 工作区搜索命中该行且返回的 `content` 不包含行尾 `\r`
- **AND** 图层统计计数与单文件搜索/FILTER 一致

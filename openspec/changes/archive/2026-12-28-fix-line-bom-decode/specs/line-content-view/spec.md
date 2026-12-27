# line-content-view Delta

## ADDED Requirements

### Requirement: 物理行行首 BOM 字符作为内容保留

系统 SHALL 仅在文件起点跳过编码 BOM（由行索引用 `bom_length` 处理）；逐行解码、搜索匹配、过滤、转换、统计、工作区搜索结果内容、渲染与导出 MUST NOT 再次剥离行首 BOM 字节/码元。行内 `U+FEFF` 字符（包括合并日志分段的 BOM、双重 BOM 或合法零宽字符）MUST 作为行内容保留，且 UTF-8/UTF-16 的字节匹配与解码文本匹配语义一致。

#### Scenario: 中间行行首 BOM 保留

- **WHEN** UTF-8 日志为 `alpha\n\u{feff}ERROR beta\n`（第二行以 `U+FEFF` 开头）
- **THEN** 读取第二行返回 `\u{feff}ERROR beta`，不过滤也不丢失行首字符
- **AND** 正则 `^\u{feff}ERROR` 的搜索、FILTER、有序 TRANSFORM 与层统计均命中第二行
- **AND** 工作区搜索返回的 `content` 保留行首 `\u{feff}`

#### Scenario: UTF-16 行首 BOM 码元保留

- **WHEN** UTF-16 LE/BE 日志的中间行以 `U+FEFF` 开头（码元字节序列与 BOM 相同）
- **THEN** 读取/搜索/过滤/渲染该行时保留该字符
- **AND** 单文件搜索字节路径与解码文本路径对同一行结果一致

#### Scenario: 文件起点 BOM 仍只跳过一次

- **WHEN** UTF-8 文件以 `EF BB BF` 开头且首行内容紧接双重 BOM（`EF BB BF EF BB BF ERROR`）
- **THEN** 行索引跳过文件起点一个 BOM，读取首行内容为 `\u{feff}ERROR`
- **AND** 单 BOM 文件（`EF BB BF hello`）首行仍为 `hello`

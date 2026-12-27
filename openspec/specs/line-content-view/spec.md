# line-content-view Specification

## Purpose
统一原生日志物理行/可见行内容读取语义：CRLF 与行尾换行不进入内容，超长行按 UTF-8 字符边界截断，行首 BOM 字符仅跳过文件起点一次，渲染、搜索分页、书签预览、过滤/统计与导出共享同一读取与 Transform 结果。

## Requirements

### Requirement: 统一的行内容读取语义

系统 SHALL 通过统一的 `LineContentView` 读取物理行与可见行：物理 offset → 有界解码 → LOGIC/Transform → 可选渲染缓存。渲染、搜索分页、书签预览与导出 MUST 共享该读取器；调用方只允许配置字节上限、是否保留截断标记与是否写入渲染缓存。

#### Scenario: Transform 在所有读取路径一致

- **WHEN** 会话启用 LOGIC/Transform 图层
- **THEN** `read_processed_lines`、`get_search_results_page`（可见与隐藏匹配）、`get_lines_by_indices`、导出返回同一变换后的内容
- **AND** 不再存在“渲染已屏蔽、导出仍是原文”的分叉

#### Scenario: CRLF 与截断边界

- **WHEN** 行包含 CRLF，或长度超过调用方字节上限
- **THEN** 返回内容不含 `\r`/`\n`
- **AND** 渲染与导出在 10000 字节处截断并追加 `... [truncated]`
- **AND** 书签预览最多读取 200 字节且不追加截断标记

#### Scenario: 可见行缓存

- **WHEN** 同一视觉索引在渲染路径被重复读取
- **THEN** 第二次命中 `session.rendering_cache`
- **AND** 不重复执行 decode 与 Transform

#### Scenario: 越界行保持 null 占位

- **WHEN** 渲染路径请求的区间包含越界或不可读位置
- **THEN** 返回数组长度不变
- **AND** 对应位置为 `null`，后续位置不压缩

### Requirement: 原生行内容读取保持 CRLF、截断与预览字节契约

原生行读取路径（`ReadVisibleLines` 渲染窗口、搜索分页、`GetLinesByIndices` 书签预览与导出快照）MUST 统一输出不含 `\r`/`\n` 的行内容，并应用当前启用的 Transform；渲染与导出 MUST 在 10000 字节处按 UTF-8 字符边界截断并追加 `... [truncated]` 标记，书签预览 MUST 最多返回 200 字节且不追加截断标记，三条路径对同一物理行 MUST 返回一致的 Transform 后文本。

#### Scenario: CRLF 与超长行渲染截断

- **WHEN** 文件包含 12000 字节的 `x` 行 + CRLF 与 `secret short` 行 + CRLF，并启用 `secret→***` Transform
- **THEN** `ReadVisibleLines` 返回第一行为 10000 个 `x` + `... [truncated]`，第二行为 `*** short`
- **AND** 两行均不含 `\r` 或 `\n`

#### Scenario: 书签预览按 200 字节截断

- **WHEN** 对 12000 字节 ASCII 行与 100 个中文字符（300 字节）行调用 `GetLinesByIndices`
- **THEN** ASCII 预览为前 200 字节；中文预览为 66 个字符（198 字节）
- **AND** 预览不包含 `... [truncated]` 且不含 `\r`

#### Scenario: 搜索分页与导出一致

- **WHEN** 搜索命中 `secret short` 行并请求搜索分页与导出快照
- **THEN** 搜索分页与导出内容均为 `*** short`（应用 Transform、移除 `\r`）
- **AND** 导出中超过 10000 字节的行同样带截断标记

### Requirement: 核心可见行渲染遵循统一 CRLF 与 10000 字节截断契约

核心 `render_visible_rows` 在计算渲染段前 MUST 与宿主行读取路径一致：移除 `\r`、将行内 `\n` 替换为空格；按 UTF-8 字符边界截断到 10000 字节并在发生截断时追加 `... [truncated]`；随后应用 Transform 图层。由此长行截断后不可见的匹配 MUST NOT 产生超出截断文本范围的段偏移；CRLF 行清洗后 MUST NOT 匹配 `\r`。

#### Scenario: 超长行截断后段不越界

- **WHEN** 行内容为 11000 个 `x` 后跟 ` ERROR\r\n`，HIGHLIGHT 查询 `ERROR`
- **THEN** 截断文本仅含前 10000 字节与截断标记，无 `ERROR`
- **AND** `render_visible_rows` 返回的 `segments` 为空（不得出现 `start=11001` 等越界段）

#### Scenario: CRLF 清洗后不匹配回车

- **WHEN** 行内容为 `alpha\r\n`，HIGHLIGHT 使用 regex `\r`
- **THEN** `render_visible_rows` 返回的 `segments` 为空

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

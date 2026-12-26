# Spec Delta

## ADDED Requirements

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

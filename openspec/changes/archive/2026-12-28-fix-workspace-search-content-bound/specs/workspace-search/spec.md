## ADDED Requirements

### Requirement: 工作区匹配行内容按统一字节上限截断

`search_workspace` 返回的每条匹配行 `content` MUST 经共享行内容截断契约处理：移除 CR、行内 LF 替换为空格，按 UTF-8 字符边界最多保留 10000 字节，并在发生截断时追加 `... [truncated]`；未超过上限的行内容与行首 BOM 字符 MUST 保持原样。该行为 MUST 与渲染/导出的 10000 字节截断契约一致，避免超长日志行导致响应与界面无界放大。

#### Scenario: 超长 ASCII 匹配行截断

- **WHEN** 工作区日志某行包含 10000 字节以上的 ASCII 内容并命中查询
- **THEN** 返回的 `content` 仅包含前 10000 字节并追加 `... [truncated]`
- **AND** `line` 仍为正确的 1-based 物理行号

#### Scenario: 多字节 UTF-8 边界截断

- **WHEN** 超长匹配行由 3 字节中文字符组成且第 10000 字节落在字符内部
- **THEN** 截断结果回退到最近 UTF-8 字符边界（9999 字节）并追加 `... [truncated]`
- **AND** `content` 为合法 UTF-8 且长度不超过截断上限加标记

#### Scenario: 短行与行首 BOM 不受影响

- **WHEN** 匹配行长度未超过 10000 字节（含行首 `U+FEFF` 字符）
- **THEN** `content` 与原始解码行内容一致，不追加截断标记

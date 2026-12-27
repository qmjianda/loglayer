# workspace-search Delta

## ADDED Requirements

### Requirement: 工作区搜索资源上限与不完整结果提示

`search_workspace` MUST 尊重请求的 `max_results=0` 语义（不返回任何匹配），并在存在匹配或工作区文件数超过服务端枚举上限（2000）导致结果可能不完整时 MUST 返回 `truncated: true`；恰好达到上限且没有更多匹配/文件时 MUST NOT 误报截断。前端工作区搜索视图在 `truncated: true` 且总匹配数为 0 时 MUST 显示结果可能不完整的提示，不得只展示误导性的「没有找到匹配」空态。

#### Scenario: 请求零上限

- **WHEN** 日志含匹配行，用户通过 RPC 请求 `max_results=0`
- **THEN** 返回 `total=0` 且不包含文件分组
- **AND** 因仍有匹配未返回而标记 `truncated=true`
- **AND** 工作区没有匹配时 `max_results=0` 返回 `truncated=false`

#### Scenario: 文件枚举达到上限

- **WHEN** 工作区包含超过 2000 个可搜索日志文件且查询仍有命中
- **THEN** 最多扫描前 2000 个文件并返回其中匹配
- **AND** 结果必须标记 `truncated=true`，不得静默遗漏其余文件
- **AND** 恰好 2000 个文件且无更多文件时不误报截断

#### Scenario: 零结果但结果不完整的前端提示

- **WHEN** 工作区搜索返回 `files: []`、`total: 0`、`truncated: true`
- **THEN** 视图显示「没有找到匹配」的同时显示「部分文件未搜索，结果可能不完整」提示

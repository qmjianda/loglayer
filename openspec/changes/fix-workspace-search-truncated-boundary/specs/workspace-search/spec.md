# Spec Delta

## ADDED Requirements

### Requirement: 工作区搜索截断标记仅在实际超出上限时置位

`search_workspace` 在匹配数恰好等于 `max_results` 且工作区（含当前文件剩余行与其它文件）没有更多匹配时 MUST 返回 `truncated: false`；仅当收满 `max_results` 后确实发现下一条匹配 MUST 返回前 `max_results` 条并置 `truncated: true`。MUST NOT 仅因上限已达到且后面还有不匹配行/无命中文件就误报截断。

#### Scenario: 恰好等于上限无误报

- **WHEN** 工作区含 2 条匹配的日志与无命中日志，查询 `max_results=2`
- **THEN** 返回 `total=2` 且 `truncated=false`

#### Scenario: 实际超出上限标记截断

- **WHEN** 工作区含 2 条匹配，查询 `max_results=1`
- **THEN** 返回 `total=1` 且 `truncated=true`

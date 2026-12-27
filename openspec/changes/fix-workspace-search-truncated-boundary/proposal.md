# Proposal

## Why

`workspace-search` 规定仅当匹配数**超过** `max_results` 时才返回前 `max_results` 条并标记 `truncated: true`；旧 Python 流式消费 rg 结果也只在收满上限后又收到下一条 match 时置截断。

原生 `search_workspace_impl` 在循环顶部检查 `if total >= max_results { truncated = true; break; }`，未确认是否还有下一条匹配：单文件恰好 N 条命中后只要后面还有任意不匹配行、或工作区在命中文件后还有任意其它文件（即使 0 命中），都会误报 `truncated: true`。前端 `WorkspaceSearchPanel` 据此显示“仅显示前 N 条，请缩小范围”，误导用户，而实际结果完整。

先红：新增宿主测试 `workspace_search_exact_limit_is_not_marked_truncated`；文件 `a.log` 有 2 条 `hit` + `b.log` 无命中，`max_results=2` 初始返回 `total=2, truncated=true`（期望 `false`）；同时验证 `max_results=1` 时确为 `truncated=true`。

## What Changes

- 移除文件/行循环顶部 `total >= max_results` 即置 truncated 的提前判断；改为仅在发现**下一条匹配**且 `total >= max_results` 时才置 `truncated = true` 并停止，保留已收集的上限内结果与当前文件部分结果。
- 恰好达到上限后继续扫描剩余行/文件以确认是否还有匹配；无更多匹配时保持 `truncated=false`，有更多匹配才为 true。
- 新增宿主测试覆盖单文件恰好上限 + 其它无命中文件、以及超过上限两种场景。

## Capabilities

### Modified Capabilities

- `workspace-search`：结果截断标记仅在实际存在超过 `max_results` 的匹配时置位；恰好等于上限不得误报截断。

## Impact

- 本地宿主：`crates/loglayer-local/src/host.rs`
- 无协议/前端变化、不改版本号。

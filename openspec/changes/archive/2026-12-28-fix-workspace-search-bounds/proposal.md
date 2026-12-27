# Proposal

## Why

工作区搜索在结果上限、文件枚举上限与前端空结果分支三处的截断语义不一致：

- `search_workspace_impl` 将 `max_results` 强制 `clamp(1, 5000)`，请求 `max_results=0` 时仍返回 1 条匹配，违反 `workspace-search`「总匹配数不超过请求上限」；
- `walk_workspace_files` 在收集到 2000 个日志文件后静默停止，未向调用方返回截断信号，大型工作区会漏搜其余文件且 `truncated` 仍为 `false`，违反规范中「结果上限」需标记截断的语义，用户会误以为工作区已全部搜索；
- 前端 `WorkspaceSearchPanel` 在 `total === 0` 时只显示「没有找到匹配」，忽略 `truncated: true`，当文件枚举达到上限但已扫描文件无命中时，用户看不到任何「结果可能不完整」提示。

## What Changes

- `walk_workspace_files` 返回 `bool`，仅当存在因达到上限未收集的下一个可搜索日志文件时返回 `true`（恰好等于上限且无更多文件返回 `false`）；`search_workspace_impl` 将其并入结果 `truncated`。
- `search_workspace_impl` 允许 `max_results=0`：返回空结果，若存在匹配则标记 `truncated: true`；服务端上限 5000 作为常量与文件上限 2000 一并收敛命名。
- `WorkspaceSearchPanel` 在零结果但 `truncated` 为真时显示「部分文件未搜索，结果可能不完整」提示。
- 新增先红后绿测试：宿主零上限/文件枚举上限/无更多文件不误报，CLI 目录遍历辅助函数契约，前端零结果截断提示。

## Capabilities

### Modified Capabilities

- `workspace-search`：新增「工作区搜索资源上限与不完整结果提示」Requirement。

## Impact

- 宿主：`crates/loglayer-local/src/{main,host}.rs`
- 前端：`frontend/src/components/WorkspaceSearchPanel.tsx` 及其测试
- 协议/README/HelpPanel/版本号/依赖无变化

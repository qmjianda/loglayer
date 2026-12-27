# Proposal

## Why

工作区搜索开启正则后提交非法表达式（如 `[`）时，旧 Python 后端会返回包含“搜索表达式无效”语义的可读中文错误；新 Rust 宿主 `search_workspace_impl` 直接将 `LineMatcher::compile` 的原始 `regex parse error` 通过 `map_core_error` 返回，前端展示 `工作区搜索失败: regex parse error ...`，缺少既有中文“搜索表达式无效”提示，违反 `workspace-search`「工作区搜索错误表达式反馈」要求。

先红：新增宿主 `workspace_search_invalid_regex_reports_readable_error`，当前错误消息仅为 `regex parse error: ... unclosed character class`。

## What Changes

- `search_workspace_impl` 在 `LineMatcher::compile` 返回 `CoreError::InvalidPattern` 时映射为 `RpcError::invalid_input(format!("搜索表达式无效: {detail}"))`；其他错误保持原映射。
- 前端现有 `searchWorkspace` 捕获路径与 `WorkspaceSearchPanel` 错误态/重试入口不变，显示消息自然包含中文“搜索表达式无效”。
- 不改变合法正则/普通搜索/工作区遍历/取消语义。

## Capabilities

### Modified Capabilities

- `workspace-search`：非法正则表达式返回包含中文“搜索表达式无效”语义的错误文案。

## Impact

- 本地宿主：`crates/loglayer-local/src/host.rs`
- 协议/前端无变化、不改版本号。

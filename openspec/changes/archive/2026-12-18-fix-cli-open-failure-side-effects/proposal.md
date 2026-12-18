# Proposal

## Why

CLI 路径应用层 `apply_cli_paths` 打开文件前无条件 `bridge.set_workspace_dir(os.path.dirname(abs_path))`：

- 损坏 gzip 等导致 `open_file` 失败的 CLI 文件路径，仍会提前切换工作区并创建 `.loglayer/cache.db` 与 `workspace.db`（甚至触发遗留文件清理），绕过了 PR #86/#92/#93 建立的 `open_file` 失败路径无副作用契约；
- 已有工作区时，CLI 仅打开一个文件也会擅自切换当前工作区，而前端 `workspaceRoot` 只会在目录路径时收到 `workspaceOpened`，造成前后端工作区认知不一致。

## What Changes

- `apply_cli_paths` 文件分支移除预置 `set_workspace_dir`，直接调用 `open_file`：工作区由 `open_file` 在成功打开且编码解析后按需初始化（无工作区时以文件目录为根），失败路径零磁盘/状态副作用。
- 目录分支保持显式切换工作区并广播 `workspaceOpened`；已有工作区时打开文件保留当前工作区。
- 新增 3 个集成测试：损坏 gzip 失败无 `.loglayer`/工作区副作用、合法文件成功初始化工作区、已有工作区不被文件路径切换。

## Capabilities

### Modified Capabilities

- `file-open-side-effects`：补充 CLI 文件路径失败无工作区副作用与成功路径工作区初始化规则。

## Impact

- 后端：`backend/loglayer/cli.py`、`tests/integration/test_cli_path_open.py`。

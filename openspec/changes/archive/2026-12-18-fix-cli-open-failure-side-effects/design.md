# Design

## Context

`open_file` 已经实现“仅在文件映射成功且编码解析成功后初始化工作区与缓存”；CLI 层此前自行提前切换工作区是为了让文件打开时使用其父目录作为缓存工作区，但这导致失败路径副作用与已有工作区被强行切换。

## Decisions

- 文件分支不再调用 `set_workspace_dir`，完全委托 `open_file`：
  - 无工作区时 `open_file` 成功后自动以文件所在目录初始化工作区（既有 `open_file` 行为，单文件 CLI 启动场景不变）；
  - 已有工作区时保留现有工作区（与 `apply_cli_paths` 文档“目录切换工作区并广播”一致，避免仅打开文件就改变应用工作区）。
- `cli_file_id(abs_path)` 作为参数在 `open_file` 调用前求值，文件在检查后消失时 `os.stat` 失败被现有 try/except 捕获并返回错误，不产生工作区副作用。
- 目录分支不变：显式 `set_workspace_dir` 并广播 `workspaceOpened`。

## Risks

- 低风险：启动时仅传文件路径的新桥接场景仍得到父目录工作区（新增测试覆盖）；已有工作区仅打开文件的场景改为保持工作区，符合文档表述与前端状态一致性。

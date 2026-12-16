# Proposal

## Why

工作区搜索 E2E 偶发点击结果后文件仍空白：选择工作区文件夹后在恢复读取尚未返回前打开文件，迟到的恢复结果会 `setFiles([])`/覆盖文件列表，清掉刚打开的文件。此外 E2E helper 只等待“任意可见日志行/任意匹配 tab”，无法确认目标文件面板已激活并进入 ready，放大了竞态与误判。

## What Changes

- 工作区恢复期间若用户主动修改文件列表（打开/关闭/切换），视为取消本次恢复：迟到的布局/配置结果不得覆盖文件列表、激活文件或触发恢复文件打开；无用户操作时行为不变。
- 文件面板容器暴露 `data-log-panel-file`（路径）与 `data-log-panel-state`（loading/ready/empty），E2E helper 增加 `wait_for_active_file` / `active_log_view` 并以目标文件路径等待面板 ready。
- 更新受影响的 E2E 用例（打开文件 helper、非激活标签关闭、工作区搜索结果打开）使用确定性等待。
- 新增工作区恢复竞态单测（无配置返回、有配置返回、布局读取期间）并运行目标 E2E 多轮验证。

## Capabilities

### New Capabilities

- `workspace-restore-safety`: 工作区异步恢复不得覆盖恢复期间的用户文件操作。
- `e2e-deterministic-panel-waits`: 文件面板状态属性与按目标文件定位的确定性 E2E 等待。

### Modified Capabilities

（无）

## Impact

- 前端：`frontend/src/hooks/useWorkspaceConfig.ts`、`frontend/src/components/EditorArea.tsx`
- 测试：`frontend/src/hooks/useWorkspaceConfig.restore.test.ts`、`tests/e2e/helpers.py`、`tests/e2e/test_analysis_workflow.py`

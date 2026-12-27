# Spec Delta

## ADDED Requirements

### Requirement: 远程路径选择器正确归一 ~ 家目录与 Windows 根路径

`RemotePathPicker` 面包屑与父目录计算 MUST 正确处理特殊路径前缀：

- Unix 路径 `~` 或 `~/...` 的面包屑 MUST 以 `~` 作为根（后续路径为 `~/logs` 等），MUST NOT 生成 `/~`；点击 `~` 面包屑 MUST 请求 `list_directory("~")`；`~` 与 `/` 的父目录 MUST 返回自身（不显示 `..`）。
- Windows 盘符路径（如 `C:\Users\me`）的面包屑 MUST 为 `C:\`、`C:\Users`、`C:\Users\me`，不得出现双反斜杠；`C:\` 的父目录 MUST 保持 `C:\`；UNC 路径 `\\server\share\dir` 保留 `\\server`、`\\server\share` 前缀。
- 普通 Unix/Windows 相对与绝对路径规范化（合并连续分隔符、保留逗号/空格）保持不变。

#### Scenario: Unix 家目录面包屑

- **WHEN** 远程路径选择器以 `initialPath="~"` 打开并点击 `~` 面包屑
- **THEN** 调用 `list_directory("~")` 且不调用 `list_directory("/~")`
- **AND** 页面不显示 `..` 父目录项

#### Scenario: Windows 盘符面包屑与父目录

- **WHEN** 路径为 `C:\Users\me`
- **THEN** 面包屑为 `C:\`、`C:\Users`、`C:\Users\me`
- **AND** `getParentPath("C:\Users") === "C:\"`，`getParentPath("C:\") === "C:\"`

#### Scenario: Unix ~ 子路径面包屑

- **WHEN** 路径为 `~/logs/app.log`
- **THEN** 面包屑为 `~`、`~/logs`、`~/logs/app.log`，`~/logs/` 的父目录为 `~`

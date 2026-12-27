# Proposal

## Why

`RemotePathPicker` 对 `~` 家目录与 Windows 根路径的路径拼接/父目录计算错误：

- Unix 点击/输入家目录 `~` 后，后端 `list_directory` 正确展开 HOME 返回条目，但前端 `currentPath` 保持 `"~"`，面包屑拼接固定加前导 `/` 得到 `"/~"`；点击该面包屑请求 `list_directory("/~")` 失败被静默吞掉，界面显示空目录且无法回到真实家目录。`getParentPath("~")` 返回 `"/"` 而非稳定家目录根，界面错误展示 `..`。
- Windows `C:\Users\me` 面包屑首轮 `accPath="C:\"`，下一轮无条件再追加分隔符生成 `C:\\Users`、`C:\\Users\\me`；根目录 `C:\` 的父目录返回 `"C:"`（驱动器相对路径）仍显示可点击 `..`。

先红：新增组件测试 `Unix 家目录路径保持 ~ 前缀面包屑且不显示错误父级`；点击 `~` 面包屑初始调用 `listDirectory("/~")`（期望 `"~"` 且不出现 `"/~"`）。

## What Changes

- 抽出并导出纯函数 `normalizeRemotePath`、`getRemoteParentPath`、`buildRemoteBreadcrumbs`：Unix 保留 `~`/`~/...` 前缀作为独立面包屑根（路径 `"~"`），`~` 与 `/` 的父目录返回自身；Windows 正确保留盘符根 `C:\`（及 UNC `\\server\share`），拼接面包屑不重复反斜杠，根目录父目录仍为 `C:\`。
- 组件 `normalizePath`/`getParentPath`/`breadcrumbs` 改用上述纯函数，Windows 面包屑分隔符显示 `\`。
- 新增组件测试（Unix 家目录面包屑点击、无 `..`）与纯函数测试（Unix `~`/`/tmp` 父目录与面包屑、Windows 盘符父目录与面包屑）。

## Capabilities

### Modified Capabilities

- `remote-dialog-fallback`：远程路径选择器家目录 `~` 与 Windows 盘符/UNC 路径必须保持正确前缀与父目录，面包屑导航不得生成 `/~` 或双反斜杠路径。

## Impact

- 前端：`frontend/src/components/RemotePathPicker.tsx`、`frontend/src/components/RemotePathPicker.test.tsx`
- 无协议/Rust 变化、不改版本号。

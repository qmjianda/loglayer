# Design

## 共享路径身份防线

新增 `frontend/src/utils/pathIdentity.ts` 作为唯一路径语义入口：

- `isWindowsPlatform()` 读取 `navigator.userAgentData.platform || navigator.platform || navigator.userAgent`，以 `/\bwin/i` 判定 Windows（避免把 `Darwin` 误判为 Windows）；所有纯函数允许显式传入 `windows` 参数以便测试两种平台语义。
- `pathKey(path, windows)`：Windows 下 `\` → `/` 并转小写；Unix 原样返回。
- `pathsEqual`：非空且 key 相等；空路径不视为同一文件。
- `isAbsoluteFsPath`：Windows 识别 `/`、盘符与 UNC（`\\server\share`）；Unix 仅识别前导 `/`。
- `baseNameForPath`：Unix 只按 `/` 分割，保留文件名中的字面反斜杠；Windows 按 `/` 与 `\` 分割。
- `resolveWorkspaceRelativePath`：Windows 还原配置相对路径时把 `\` 转为 `/`；Unix 保留字面反斜杠。

## 入口扫描结论（全仓同类路径比较）

- `frontend/src/hooks/useFileManagement.ts::findExistingFileByPath`：无条件 lower + 反斜杠归一是缺陷；改用共享 helper（含遗留 CLI 裸文件名 basename 回退，Unix basename 走平台感知）。
- `frontend/src/components/FileTree.tsx::TreeNode`：本地 `normalizePath` 无条件 lower + 反斜杠归一导致不同 Unix 文件同时激活/已打开；改用 `pathsEqual`。
- `frontend/src/App.tsx` `onFileLoaded` 待跳转路径比较与 `handleWorkspaceResult` 结果定位：同样无条件 lower + 反斜杠归一；改用 `pathsEqual`。
- `frontend/src/hooks/useWorkspaceConfig.ts::resolvePath`：还原相对路径无条件替换反斜杠；改用 `resolveWorkspaceRelativePath`。
- Rust `crates/loglayer-local/src/state.rs::to_stored_path`：无条件 `replace('\\', "/")` 在 Unix 改写文件名并可能造成书签/锚点/历史键冲突；仅 Windows 归一。
- 已核对无问题：`RemotePathPicker` 已有 `normalizeRemotePath(path, isWindows)` 平台参数；`EditorArea`/`useFileActions` 中的路径比较均来自同一来源的精确字符串（非跨来源归一）；`utils/index.ts::basename` 为跨平台展示工具并保持既有兼容（其反斜杠分割在 Unix 文件名展示属低风险边缘，不在本轮身份比较范围内）。

## 风险

- 平台检测依赖浏览器 `navigator` 标签；测试通过显式 `windows` 参数覆盖两种语义，浏览器运行时在 Linux/macOS/Windows Chromium 上分别返回正确标签。
- Unix 路径含字面反斜杠属罕见文件名；修复后仅恢复其真实语义，不改变常规 `/` 路径行为。

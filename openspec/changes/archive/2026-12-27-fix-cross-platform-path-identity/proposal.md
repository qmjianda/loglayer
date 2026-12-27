# Proposal

## Why

前端路径身份比较（`useFileManagement.findExistingFileByPath`、`FileTree` 激活/已打开标记、`App` 工作区结果定位与待跳转匹配）以及工作区相对路径还原无条件套用 Windows 语义：统一转小写并把 `\` 转为 `/`。在大小写敏感、反斜杠为合法文件名字符的 Unix 上，这会把 `/tmp/App.log` 与 `/tmp/app.log`、`/tmp/a\b.log` 与 `/tmp/a/b.log` 误判为同一文件：打开第二个文件时只激活旧文件，文件树同时高亮/标记两个不同文件，工作区搜索跳转可能命中错误面板。

Rust 侧 `state::to_stored_path` 同样无条件把 `\` 替换为 `/`，导致 Unix 上含字面反斜杠文件的文件历史、书签/锚点键被改写，甚至与另一路径发生键冲突；前端恢复时再次替换反斜杠，形成同族两端漂移。

先红证据：
- `useFileManagement.test.tsx` 新增 Unix 大小写/反斜杠用例 2 条失败；
- `FileTree.test.tsx` 新增仅大小写不同文件激活/已打开用例失败（两行同时 `aria-selected=true`、两个“已打开”圆点）；
- `useWorkspaceConfig.restore.test.ts` 新增相对路径字面反斜杠还原用例失败（`/workspace/logs/a\b.log` 被改成 `/workspace/logs/a/b.log`）；
- Rust `state::persistence_tests::stored_paths_preserve_platform_separator_semantics` 失败（`logs/a\b.log` 变为 `logs/a/b.log`）。

## What Changes

- 新增共享 `frontend/src/utils/pathIdentity.ts`：`isWindowsPlatform`/`platformIsWindows`、`pathKey`、`pathsEqual`、`isAbsoluteFsPath`、`baseNameForPath`、`resolveWorkspaceRelativePath`，统一按运行平台选择路径语义（Windows 忽略大小写并统一分隔符；Unix 原样保留大小写与反斜杠）。
- `useFileManagement`、`FileTree`、`App`（待跳转匹配与工作区搜索定位）、`useWorkspaceConfig` 改用共享防线，移除各处重复的 `replace(/\\/g, '/').toLowerCase()` 实现。
- Rust `crates/loglayer-local/src/state.rs::to_stored_path` 仅在 `cfg(windows)` 把分隔符归一为正斜杠，Unix 保留字面反斜杠（书签/锚点键、文件历史与工作区配置同步受益）。

## Capabilities

### New Capabilities

- `cross-platform-path-identity`：定义跨平台路径身份比较、文件树/跳转匹配与工作区相对路径存储还原的平台语义。

## Impact

- 前端：`frontend/src/utils/pathIdentity.ts`、`useFileManagement.ts`、`FileTree.tsx`、`App.tsx`、`useWorkspaceConfig.ts` 及对应测试。
- 后端：`crates/loglayer-local/src/state.rs` 路径存储助手与持久化单测。
- 无协议/版本号/依赖/发布变更。

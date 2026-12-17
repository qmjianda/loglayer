# Proposal

## Why

`useFileManagement.handleOpenFileByPath` 的重复文件判断过宽：

```ts
fp === target || fn === target || fp === targetBase || fn === targetBase || fp.endsWith(target) || fn.endsWith(target)
```

- 已有 `/tmp/a/app.log` 时打开 `/tmp/b/app.log`：`fn === targetBase` 命中，错误激活旧文件而不打开新文件。
- 已有 `/other/logs/app.log` 时打开 `/logs/app.log`：`fp.endsWith(target)` 命中，同样错误激活旧文件。
- 多个服务日志同名/同后缀目录时，工作区搜索、最近文件、文件选择打开都可能切到错误面板。

## What Changes

- 抽纯函数 `findExistingFileByPath(files, path)`：绝对路径只做规范化后精确匹配；仅对历史遗留的非绝对路径（如 CLI 裸文件名）保留 basename 兼容回退，不再对绝对路径/同 basename 做模糊后缀匹配。
- `handleOpenFileByPath` 改用该函数；补相同 basename 不同目录、后缀重叠路径、精确路径、遗留裸文件名兼容测试。

## Capabilities

### Modified Capabilities

- `file-activation-resilience` / `app-shell-controls`：补充打开文件路径去重精确匹配契约。

## Impact

- 前端：`frontend/src/hooks/useFileManagement.ts` 及测试。
- 无后端/存储/依赖变更。

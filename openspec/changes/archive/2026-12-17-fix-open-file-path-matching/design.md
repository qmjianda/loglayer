# Design

## Context

现有匹配把 `f.name`（仅 basename）与 `f.path` 混在同一个或条件里，还使用 `endsWith(target)`，导致绝对路径也走模糊匹配。历史兼容需求只有：旧 CLI 文件条目 `path` 可能只是文件名（非绝对路径）。

## Decisions

- `normalizePath`：反斜杠转 `/`、lower-case，保持现有跨平台大小写不敏感语义。
- `isAbsolutePath`：以 `/` 开头或 `^[a-z]:/`（Windows 盘符）。
- `findExistingFileByPath(files, path, name)`：
  - 非绝对 target：保留原相对/文件名匹配语义（`fp===target || fn===target || fp.endsWith('/'+target) || fn===targetBase` 等）。
  - 绝对 target：仅 `fp === target` 精确匹配；或现有文件 `path` 非绝对（遗留 CLI 裸文件名）且 equals target basename；或 path 为空且 name 等于 target basename。
  - 不再用 `fn === targetBase` 对绝对路径的现有文件做同名匹配，也不使用路径后缀 `endsWith(target)`。
- `handleOpenFileByPath` 调用该纯函数，未命中则 `addNewFiles`。

## Non-Goals

- 不改变 workspace 内文件去重（按绝对路径）与恢复路径解析。
- 不迁移已存在的重复文件状态。

# Proposal

## Why

`useRecentFiles.normalizeRecentFiles` 只检查 path/name 是字符串，不校验非空、重复路径与 `lastOpened` 类型。localStorage 被手工/旧版本写脏后，最近文件面板可能出现空路径、重复条目（React key 冲突）或非法时间；点击空路径会打开失败。

## What Changes

- 读取时 trim path/name，拒绝空值；按 path 去重（保留数组中最新的第一条）；`lastOpened` 仅接受有限正数，否则归 0。
- 最多保留 12 条，保持现有顺序与 API。
- 新增脏数据测试：重复路径、空 path/name、非法 lastOpened、非数组、非对象条目。

## Capabilities

### New Capabilities

- `recent-files-validation`: 最近文件列表读取时的结构/去重/类型规范化。

### Modified Capabilities

（无）

## Impact

- 前端：`frontend/src/hooks/useRecentFiles.ts`、`frontend/src/hooks/useRecentFiles.test.ts`

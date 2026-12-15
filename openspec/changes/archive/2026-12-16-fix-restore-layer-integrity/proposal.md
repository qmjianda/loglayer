# Proposal

## Why

`useWorkspaceConfig.normalizeRestoredLayers` 过滤非法条目后直接返回，未处理重复图层 ID 与孤立的 `groupId`。工作区数据被旧版本/手工改脏时：

- 重复 ID 会成为重复 React key，按 ID 更新/删除会同时影响多个图层；
- 子图层 `groupId` 指向不存在或非 FOLDER 的图层时，图层可能从树中消失，用户看不到也无法删除。

## What Changes

- 恢复时按 `id` 去重（保留首条）；收集所有 FOLDER id，把指向不存在/非 FOLDER 的 `groupId` 清空，使子图层回到顶层可见。
- 保持现有非法条目过滤、config 补齐、isCollapsed 默认折叠行为。
- 新增脏数据测试：重复 ID、孤立 groupId、groupId 指向非文件夹、合法父子关系保留。

## Capabilities

### New Capabilities

- `restored-layer-integrity`: 工作区恢复图层的 ID 唯一性与父子关系完整性。

### Modified Capabilities

（无）

## Impact

- 前端：`frontend/src/hooks/useWorkspaceConfig.ts`、`frontend/src/hooks/useWorkspaceConfig.restore.test.ts`

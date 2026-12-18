# Proposal

## Why

应用包含嵌套 FOLDER 的图层预设时，`useLayerManagement.applyPreset` 新建内层 FOLDER 直接展开原预设条目，保留了旧预设父 FOLDER 的 `groupId`（旧 id 未重新映射到新建 FOLDER 的实际 id）：

- 内层 FOLDER 与其中子图层指向不存在的父节点，在 `LayersPanel` 递归渲染中完全不显示（孤儿），但图层仍在管线中生效，用户看不到也无法移除；
- 预设数组顺序不保证父在前时，新建普通图层/文件夹的 `groupId` 映射也可能落空。

## What Changes

- `applyPreset` 新建 FOLDER 与普通图层时先清空旧 `groupId`，记录 `(layer, oldFolderId)`；遍历完预设的所有 FOLDER 并建立 `folderIdMap` 后统一解析 `groupId`，无匹配父节点时回落顶层而非孤儿。
- 现有同名 FOLDER 合并/启用语义不变。
- 新增嵌套 FOLDER 预设与子项先于父 FOLDER 的乱序预设两个组件级回归测试。

## Capabilities

### Modified Capabilities

- `right-inspector-panel`：补充图层预设应用时嵌套/乱序 FOLDER 的 `groupId` 重映射契约。

## Impact

- 前端：`frontend/src/hooks/useLayerManagement.ts`、`frontend/src/hooks/useLayerManagement.test.ts`。

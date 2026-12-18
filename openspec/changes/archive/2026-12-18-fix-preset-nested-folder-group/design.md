# Design

## Context

预设以平铺图层数组持久化，`FOLDER` 通过 `groupId` 关联父图层。`applyPreset` 为避免旧 id 冲突会给新建图层生成随机 id，因此必须把预设中的旧 FOLDER id 映射到应用后的实际 FOLDER id。

## Decisions

- 新建 FOLDER 与普通图层时把 `groupId` 统一置为 `undefined`，并加入 `pendingGroups` 队列记录原 `oldFolderId`。
- 遍历结束后用完整 `folderIdMap` 二次解析：`layer.groupId = oldFolderId ? folderIdMap.get(oldFolderId) : undefined`。这样父预设条目先或后出现结果一致，且原预设引用了不存在的父 id 时自然回落顶层，避免不可见孤儿。
- 复用现有同名 FOLDER 或已有同类型同 name 普通图层时保留既有对象 id/groupId（启用语义），不改动合并行为。

## Risks

- 低风险：仅影响新建图层的 `groupId` 解析时机；既有 applyPreset 合并、类型过滤与默认预设测试保持通过，新增嵌套与乱序场景覆盖。

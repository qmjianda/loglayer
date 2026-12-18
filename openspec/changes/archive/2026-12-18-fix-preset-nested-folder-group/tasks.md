# Tasks

## 1. 验收测试（先红）

- [x] 1.1 应用含嵌套 FOLDER 预设后内层 FOLDER 的 `groupId` 指向外层实际 id，所有 `groupId` 均存在（修复前红）。
- [x] 1.2 预设数组子项先于父 FOLDER 时仍正确映射。

## 2. 实现

- [x] 2.1 `applyPreset` 新建图层延后到 `folderIdMap` 完整后统一解析 `groupId`。

## 3. 验证

- [x] 3.1 目标 vitest、全量 vitest、全量 pytest、ruff 通过。
- [x] 3.2 tsc、lint、format:check、build 通过。
- [x] 3.3 相关 e2e 通过。
- [x] 3.4 `openspec-cn validate fix-preset-nested-folder-group --strict` 通过并归档。

# Tasks

## 1. 验收测试（先红）

- [x] 1.1 `useWorkspaceConfig.restore.test.ts` 增加：
  - 重复 id 只保留首条；
  - 孤立 groupId 被清空并保留图层；
  - groupId 指向非 FOLDER 清空；合法子图层保留 groupId。
- [x] 1.2 运行目标测试确认失败（红）。

## 2. 实现

- [x] 2.1 normalizeRestoredLayers 增加 seen id 去重。
- [x] 2.2 归一化后按 folder id 集合清理无效 groupId。
- [x] 2.3 保持现有过滤/补齐默认值行为。

## 3. 验证与收尾

- [x] 3.1 目标 vitest 先红后绿；全量 `npm test` 通过
- [x] 3.2 `npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run build`
- [x] 3.3 `openspec-cn validate restored-layer-integrity --strict` 并归档

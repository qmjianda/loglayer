# Tasks

## 1. 验收测试（先红）

- [x] 1.1 `useRecentFiles.test.ts` 增加脏数据用例：
  - 空 path/name、非对象条目被丢弃；
  - 重复 path 只保留第一条；
  - 非法 `lastOpened` 归 0，合法值保留；
  - 非数组回退空数组；仍限制 12 条。
- [x] 1.2 运行目标测试确认失败（红）。

## 2. 实现

- [x] 2.1 `normalizeRecentFiles` 逐条校验、trim、去重、lastOpened 规范化。
- [x] 2.2 保持 add/remove/clear 行为不变。

## 3. 验证与收尾

- [x] 3.1 目标 vitest 先红后绿；全量 `npm test` 通过
- [x] 3.2 `npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run build`
- [x] 3.3 `openspec-cn validate recent-files-validation --strict` 并归档

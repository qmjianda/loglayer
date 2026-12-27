# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `layerEnabled.test.ts` 循环/自引用用例；初始抛 `RangeError: Maximum call stack size exceeded`。

## 2. 实现

- [x] 2.1 `isLayerEffectivelyEnabled` 改为带 `visited` 集合与深度上限 64 的迭代遍历。

## 3. 验证

- [x] 3.1 目标 vitest 6 passed。
- [x] 3.2 `npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run protocol:check`、`npm run build` 通过。
- [ ] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。

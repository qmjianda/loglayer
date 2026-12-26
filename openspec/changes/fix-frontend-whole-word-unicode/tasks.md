# Tasks

## 1. 复现（红）

- [x] 1.1 新增 `registry.test.ts` 整词 Unicode 边界测试；初始失败：`发生ERROR报错`、`错误ERROR报错` 产生高亮段（期望无段）。

## 2. 实现

- [x] 2.1 `buildMatcher` 整词分支使用 Unicode 属性转义前后瞻（`u` 标志，失败回退 ASCII 包裹）。
- [x] 2.2 `getLevelMatcher` 使用同样 Unicode 整词前后瞻（`giu`，失败回退 `\b`）。

## 3. 验证

- [x] 3.1 `npx vitest run frontend/src/rendering/registry.test.ts`：29 passed。
- [ ] 3.2 前端 tsc/lint/format/protocol/build 全通过，Rust `cargo test --workspace`/`cargo check --workspace` 通过，`openspec-cn validate --strict` 通过。
- [ ] 3.3 推送分支、CI + light E2E 全绿后合并 PR，并归档本变更到主规范。

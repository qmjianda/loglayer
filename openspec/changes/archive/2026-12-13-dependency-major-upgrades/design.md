# Design

## Decisions

1. **逐项升级，独立验证**
   - 每个包升级后先跑 `npx tsc --noEmit` + `npm run build`；涉及运行时依赖再跑相关 vitest 与 e2e。
   - 任一项无法在合理改动内通过，则回退该项并记录阻塞原因，不阻塞已完成项。

2. **Node 版本**
   - Vite 8 要求现代 Node；将 `engines.node` 提升到 `>=22.12`，CI 矩阵保持 Node 22/24。

3. **不做代码风格迁移**
   - 升级只处理编译/运行兼容；不借机改业务逻辑或重排测试。

## Test Strategy

- 每项：`npx tsc --noEmit`、`npm run build`、`npm run lint`、相关 vitest。
- 全部完成后：`npm test`、`npm run e2e`。
- 若某项失败且无法小改通过，回退并在 tasks 记录。

## Risks / Trade-offs

- dockview 8 与 Vite 8 可能有 breaking API；优先保留现有行为，必要时只做适配层小改。
- TypeScript 7 可能改变类型推断；以 tsc/build 为准，不引入 `any` 绕过。

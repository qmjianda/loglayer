# Proposal

## Why

季度依赖盘点显示多个核心依赖落后一个大版本：`lucide-react` 0.x → 1.x、`dockview` 7.x → 8.x、`vite` 6.x → 8.x、`eslint` 9.x → 10.x、`typescript` 5.8 → 7.x。长期滞后会让后续升级窗口越来越窄。

## What Changes

按风险从低到高逐项升级，每项独立验证：

1. `lucide-react` → 1.x（仅图标导入，build/测试验证）。
2. `dockview`/`dockview-react` → 8.x（分屏 API，tsc + split e2e 验证）。
3. `vite` + `@vitejs/plugin-react` → 8.x/6.x（构建链，build/e2e 验证）。
4. `eslint`/`@eslint/js`/`typescript-eslint` → 10.x（lint 配置，lint 门槛）。
5. `typescript` → 7.x（tsc 严格检查）。
6. 同步 `engines.node` 与 CI Node 版本；提交 lockfile。

## Capabilities

### New Capabilities

- `dependency-major-upgrades`: 大版本升级的验证门槛与回滚约束。

### Modified Capabilities

（无）

## Impact

- `package.json` / `package-lock.json`
- 可能的 `vite.config.ts`、ESLint 配置、`tsconfig.json`
- `.github/workflows/ci.yml`、`AGENTS.md`（Node 版本）

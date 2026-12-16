# Tasks

## 1. 验收测试（先红）

- [x] 1.1 新增 `frontend/src/utils/logger.test.ts`：验证 `VITE_DEBUG` 开关下 debug 静默/输出、`[Module]` 前缀、附加参数透传与 error/warn 始终输出。
- [x] 1.2 在测试中加入源码扫描：非测试源码（排除 `utils/logger.ts`）不存在 `console.` 直接调用。
- [x] 1.3 在测试中验证 `timingLog` 在 `VITE_TIMING=1` 经统一 logger 输出 `[Timing]` 且关闭时无输出。
- [x] 1.4 运行 `npx vitest run frontend/src/utils/logger.test.ts` 确认失败（红）。

## 2. 统一 logger 与迁移

- [x] 2.1 新增 `frontend/src/utils/logger.ts`（`isDebugEnabled`、`logger.debug/info/warn/error`）。
- [x] 2.2 迁移 22 个非测试文件的 74 处 `console.*`：带前缀拆分模块名，调试性日志降为 `logger.debug`，无前缀调用补齐模块前缀。
- [x] 2.3 `LogViewer.tsx` 移除 `(import.meta as any)` 自建开关与 `eslint-disable no-console` 注释，改为 `isDebugEnabled()` 预判 + `logger.debug`；`timing.ts` 改经 `logger.info('Timing', ...)` 且保留 `VITE_TIMING` 门控。
- [x] 2.4 在 `eslint.config.js` 增加业务源码 `no-console: error` 规则（豁免 `utils/logger.ts` 与测试）；运行 `npm run lint` 确认通过。

## 3. 依赖清理与验证

- [x] 3.1 移除 `package.json`/`package-lock.json` 中未使用的 `react-resizable-panels`，验证全仓无 import 且 `npm test`/`npm run build` 通过。
- [x] 3.2 运行 `npx prettier --write frontend/src`、`npm run format:check`、`npx tsc --noEmit`、`npm run lint`、`npm test`、`npm run build` 全部通过。
- [x] 3.3 运行后端 `python3 -m pytest -q` 与 `ruff check backend tests` 确认无回归，并运行 `openspec-cn validate frontend-debug-logging --strict`。

## Workflow follow-up

- 在最终验证通过后归档该变更并同步主规范。

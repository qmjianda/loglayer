# Proposal

## Why

前端 22 个文件仍有 74 处直接 `console.*` 调用（含模块加载即输出的 `[Bridge] Connecting...`、无条件 `console.debug` 及热路径散落的 `// eslint-disable-next-line no-console`），没有统一的前端调试日志工具与开关；既有 `LogViewer` 还自行以 `import.meta as any` 读取 `VITE_DEBUG`。这既违反项目 Debug 日志规范（统一前缀、统一开关、热路径零开销），也让调试输出无法一键整体控制。

## What Changes

- 新增 `frontend/src/utils/logger.ts`：提供 `isDebugEnabled()`（基于构建期 `import.meta.env.VITE_DEBUG === '1'`）与 `logger.debug/info/warn/error`，所有输出统一 `[Module] message` 前缀；`debug` 默认静默且关闭时不拼接字符串，`info/warn/error` 始终输出。
- 将全部业务源码中的 74 处 `console.*` 迁移到统一 `logger`：原调试性 `console.log/debug`（App/Bridge/WorkspaceConfig/useBookmarks/LogViewer 等）降为 `logger.debug`（默认静默、`VITE_DEBUG=1` 开启）；错误/警告保留原模块前缀与参数并补齐缺失前缀。
- `LogViewer` 热路径移除 `(import.meta as any)` 自建开关，改用 `isDebugEnabled()` 预判后再调用 `logger.debug`，避免关闭时字符串格式化开销；`timing.ts` 保留 `VITE_TIMING` 门控并改经 `logger.info` 输出。
- 新增 ESLint `no-console: error` 约束（`utils/logger.ts` 与测试除外），阻止后续业务代码绕过统一 logger。
- 顺带清理 `package.json`/`package-lock.json` 中未使用的依赖 `react-resizable-panels`（源码 0 处 import）。
- 新增 `frontend/src/utils/logger.test.ts`：验证开关、前缀/参数透传、源码扫描无直接 `console` 与 timing 输出兼容；更新受影响的测试（如有）。

## Capabilities

### New Capabilities

- `frontend-debug-logging`: 前端统一日志工具、构建期调试开关语义、`[Module]` 输出前缀与业务源码禁止直接调用 console 的契约。

### Modified Capabilities

（无）

## Impact

- 前端：新增 `frontend/src/utils/logger.ts` 及测试；迁移 22 个组件/hooks/工具文件；`eslint.config.js` 增加 `no-console` 规则；`frontend/src/hooks/useWorkspaceConfig.ts`、`useBookmarks.ts`、`utils/timing.ts` 等调试输出改为统一出口。
- 依赖：移除未使用的 `react-resizable-panels`（package.json/package-lock.json）。
- 行为兼容：默认（`VITE_DEBUG` 未设为 `1`）调试日志不再输出；错误/警告仍输出且保留原有参数；`VITE_TIMING=1` 的 `[Timing]` 输出保持可用。

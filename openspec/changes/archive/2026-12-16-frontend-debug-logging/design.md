# Design

## Context

参见 `proposal.md - Why`。Vite 已通过 `envDir: import.meta.dirname` 加载仓库根 `.env`（默认 `VITE_DEBUG=0`、`VITE_TIMING=0`），`frontend/src/vite-env.d.ts` 已引入 `vite/client` 类型，可直接使用 `import.meta.env.VITE_DEBUG`。现有 `LogViewer` 用 `(import.meta as any).env?.VITE_DEBUG` 自行读取并包裹多处 `// eslint-disable-next-line no-console`。

## Goals / Non-Goals

**Goals:**
- 单一日志模块承载全部前端控制台输出，统一 `[Module]` 前缀与级别语义。
- 默认关闭的调试输出（含原无条件 `console.log/debug`）无副作用；热路径可在构造字符串前判断开关。
- ESLint 强制禁止业务源码直接用 `console`。
- 保持 `VITE_TIMING=1` 性能打点可用与错误/警告可观。

**Non-Goals:**
- 不引入第三方日志库（无网络上报、日志轮转等需求）。
- 不改后端 `LOGLAYER_DEBUG` 打印工具与 `print` 风格。
- 不改变日志文案含义或异常处理逻辑（仅统一输出渠道与降级为 debug）。
- 不做日志级别运行时动态切换 UI（`VITE_DEBUG` 为构建期开关）。

## Decisions

1. **`frontend/src/utils/logger.ts` API**
   - `isDebugEnabled(): boolean`：每次调用读取 `import.meta.env.VITE_DEBUG === '1'`（Vite 构建期内联常量比较，O(1) 且无字符串开销）。
   - `logger.debug(module, message, ...args)`：`isDebugEnabled()` 为 false 直接返回；为 true 时 `console.debug('[' + module + '] ' + message, ...args)`。
   - `logger.info/warn/error`：始终输出（分别 `console.log/warn/error`），统一 `[Module] message` 前缀与附加参数透传。
   - 备选：用 `console[level]` 动态方法——类型/压缩略差；保持直接调用且该文件被 ESLint 豁免。

2. **迁移规则**
   - 现有带 `[X] ` 前缀的调用拆出模块名 `X` 与剩余消息，保证输出文本形态与原来一致；无前缀调用按文件所属模块补齐前缀（如 `LogViewer`、`Icon`、`LayerRegistry`）。
   - 原 `console.log` 在 App/Bridge/WorkspaceConfig/useWorkspaceConfig 等调试性场景改为 `logger.debug`；`useBookmarks` 原 `console.debug` 改为 `logger.debug`。
   - `LogViewer`：删除 `_isDebug` 的 `import.meta as any` IIFE，改为 `const _isDebug = isDebugEnabled();`；既有 `if (_isDebug)` 与 `if (!_isDebug) return` 保留，内部调用 `logger.debug('Viewport'|'Fetch'|'Reconcile', ...)`，确保字符串拼接仍受开关保护；删除 `eslint-disable-next-line no-console` 注释。
   - `timing.ts`：保留模块级 `TIMING_ENABLED = import.meta.env.VITE_TIMING === '1'` 早退；输出改 `logger.info('Timing', parts.join(' '))` 且去掉 parts 里重复的 `[Timing]` 前缀（由 logger 统一生成），可通过 `vi.resetModules()` + `vi.stubEnv` 测试。
   - 迁移后运行 `npx prettier --write frontend/src` 统一格式。

3. **ESLint 强制约束**
   - 在 `eslint.config.js` 增加配置块：`files: ['frontend/src/**/*.{ts,tsx}']`，`ignores: ['frontend/src/utils/logger.ts', 'frontend/src/**/*.test.{ts,tsx}']`，规则 `'no-console': 'error'`。
   - 同步新增静态扫描测试作为契约（读取 `frontend/src` 源码排除 logger 与测试，断言无 `console.`）。

4. **依赖清理**
   - 从 `package.json` 与 `package-lock.json` 移除 `react-resizable-panels`（源码无 import、不参与 bundle）；使用 `npm uninstall --package-lock-only` 保证锁文件一致。

5. **测试策略（ATDD）**
   - `logger.test.ts`：stubEnv 切换 `VITE_DEBUG` 验证 debug 静默/输出/前缀/附加参数；info/warn/error 始终输出；源码无 `console.` 扫描；`timing.ts` 在 `VITE_TIMING=1` 经 logger 输出 `[Timing]` 且开关关闭时无输出。
   - 运行受影响的前端测试确认 console spy 仍正常（错误经 logger 仍调用 `console.error`）。

## Risks / Trade-offs

- [大量自动迁移可能改错多参数/模板字符串] → 迁移脚本解析括号与字符串边界，迁移后 `tsc`、ESLint（no-console）、全量测试与 Prettier 校验，并抽查 LogViewer/App/bridge_client 关键 diff。
- [测试中 `VITE_DEBUG` 模块级缓存导致开关不可测] → 开关以函数读取 `import.meta.env`，测试使用 `vi.stubEnv`/`vi.unstubAllEnvs`，必要时 `vi.resetModules()` 处理 timing 的模块级缓存。
- [移除 `react-resizable-panels` 影响未发现的动态引用] → 迁移前全仓 grep 无引用；移除后 `npm test` 与 `npm run build` 验证。
- [原调试日志改为 debug 后用户在默认配置下看不到] → 符合规范（默认关闭、按需 `VITE_DEBUG=1`）；错误/警告保持始终输出，关键用户可见状态仍由 UI 反馈。

## Migration Plan

1. 先写 `frontend/src/utils/logger.test.ts` 运行确认失败（红，模块不存在）。
2. 新增 `logger.ts`，按映射迁移 22 个文件的 74 处 `console.*`，调整 `LogViewer` 与 `timing.ts`，更新 ESLint。
3. 移除未使用依赖并更新锁文件。
4. 运行目标测试、全量 `npm test`、`tsc`、`lint`、`format:check`、`build` 与后端全量 pytest。
5. 回滚：恢复被迁移文件的 console 调用与 logger.ts 即可；依赖移除可通过 `npm install react-resizable-panels` 还原。

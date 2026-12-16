# frontend-debug-logging Specification

## Purpose
统一 LogLayer 前端所有运行期日志出口与构建期调试开关：默认关闭调试输出且无热路径开销，错误/警告仍可观测，业务源码不得直接调用 `console`。

## Requirements

### Requirement: 统一 logger 与 VITE_DEBUG 开关

前端 SHALL 提供唯一日志工具模块：`debug` 级别输出仅当构建期环境变量 `VITE_DEBUG` 等于 `"1"` 时发生，否则 MUST 不调用任何 console 方法且不产生字符串格式化；`info`、`warn`、`error` 级别 MUST 始终输出并透传附加参数。工具 MUST 暴露同步开关查询 `isDebugEnabled()` 供热路径在拼接字符串前预判。

#### Scenario: 调试关闭时 debug 静默

- **WHEN** `VITE_DEBUG` 未设置或为 `"0"`，代码调用 `logger.debug('Fetch', 'range=[0,10)')`
- **THEN** `isDebugEnabled()` 返回 false 且不调用 console 的任何方法

#### Scenario: 调试开启时输出带前缀日志

- **WHEN** `VITE_DEBUG` 为 `"1"`，代码调用 `logger.debug('Fetch', 'range=[0,10)', { rows: 10 })`
- **THEN** 输出 `[Fetch] range=[0,10)` 且附加参数 `{ rows: 10 }` 被透传

#### Scenario: 错误与警告始终输出

- **WHEN** `VITE_DEBUG` 未启用，代码调用 `logger.error('Bridge', 'request failed', error)`
- **THEN** 错误仍输出为 `[Bridge] request failed` 并携带 error 参数

### Requirement: 业务源码禁止直接调用 console

除统一日志模块自身与测试文件外，`frontend/src` 下所有 `.ts/.tsx` 源码 MUST NOT 直接出现 `console.` 调用；ESLint 配置 MUST 以 `no-console: error` 强制执行该约束（统一日志模块与测试除外）。

#### Scenario: 源码扫描无直接 console 调用

- **WHEN** 扫描 `frontend/src` 非测试 `.ts/.tsx` 文件（排除 `utils/logger.ts`）中的 `console.` 使用
- **THEN** 匹配数量为 0

#### Scenario: 直接写 console 被 lint 拦截

- **WHEN** 业务组件新增 `console.log('debug')`
- **THEN** `npm run lint` 返回非零并报告 `no-console` 错误

### Requirement: 既有调试与计时输出保持行为兼容

原无条件调试输出（Bridge 连接、关闭文件忽略、工作区恢复、书签预览等）MUST 降级为 `logger.debug`（默认静默）；`LogViewer` 热路径 MUST 通过 `isDebugEnabled()` 预判后再构造调试字符串；`VITE_TIMING=1` 时的 `[Timing]` 输出 MUST 继续生效。

#### Scenario: 热路径关闭调试零输出

- **WHEN** `VITE_DEBUG` 未启用，LogViewer 拉取可见行与渲染视口探针执行
- **THEN** 不调用 console 方法且不构造调试日志字符串

#### Scenario: 计时开关独立生效

- **WHEN** `VITE_TIMING` 为 `"1"`，调用 `timingLog('open_file.entry', 'file-1')`
- **THEN** 输出包含 `[Timing] open_file.entry` 与 `file=file-1` 的日志，且不调用业务文件内直接 console

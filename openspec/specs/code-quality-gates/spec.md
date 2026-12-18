# code-quality-gates Specification

## Purpose

定义 LogLayer 的代码质量门槛：前端经 ESLint（`--quiet` 语义，仅 error 使退出码非零）与 Prettier 格式化检查把关，后端经 ruff 把关；门槛聚焦 error 为 0，存量 warning 允许渐进收敛而不阻塞提交。

## Requirements

### Requirement: 前端 lint/格式化门槛

系统 SHALL 提供前端 ESLint 与 Prettier 配置，并以 "no error" 为门槛：`eslint --quiet`（仅 error 使退出码非零，warning 不阻塞）与格式化检查失败即视为构建失败。

#### Scenario: 存在 lint error 的提交被拦截

- **WHEN** 前端代码包含 ESLint error（如未使用变量、显式 `any` 违规等被规则标记项）
- **THEN** `npm run lint` 退出码非零
- **AND** CI/本地校验将该提交标记为失败

#### Scenario: 存量 warning 不阻塞

- **WHEN** 前端代码存在存量 lint warning（如历史 `any` 用法）
- **THEN** `npm run lint` 退出码仍为零（`--quiet` 只拦 error）
- **AND** warning 在后续改动中逐步收敛

#### Scenario: 格式不一致被检出

- **WHEN** 前端代码不符合 Prettier 格式约定
- **THEN** `npm run format:check` 退出码非零
- **AND** 可通过 `npm run format` 自动修复

### Requirement: 后端 lint 门槛

系统 SHALL 提供后端 ruff 配置，并以 "no error" 为门槛：`ruff check` 检出错误即失败。

#### Scenario: 存在 lint error 的 Python 代码被拦截

- **WHEN** 后端代码包含 ruff 标记的错误（未使用导入、未定义变量等）
- **THEN** `ruff check backend` 退出码非零
- **AND** CI/本地校验将该提交标记为失败

### Requirement: 存量代码渐进合规

系统 SHALL 允许存量代码在引入 lint 时存在 warning 而不阻塞，但新改动不得引入 error；门槛聚焦 error 而非强制一次性整改全部存量。

#### Scenario: 存量 warning 不阻塞提交

- **WHEN** 存量代码存在未被规则升级覆盖的 warning
- **THEN** 提交仍可通过（error 门槛为 0）
- **AND** warning 在后续改动中逐步收敛

### Requirement: 前端测试反馈时间

前端 `npm test` SHALL 使用环境感知的 worker 数：CI 固定 4；本地为 `min(12, max(4, availableParallelism()))`。完整测试套件 MUST 在新并发下全绿，同机参考目标 ≤180s。

#### Scenario: CI 并发保持稳定

- **WHEN** `CI` 环境变量存在
- **THEN** `maxWorkers` 为 4
- **AND** 与变更前 CI 并发策略一致

#### Scenario: 本地高核机器提速

- **WHEN** 非 CI 且 `availableParallelism()` ≥ 12
- **THEN** `maxWorkers` 为 12
- **AND** 完整 67 文件 / 360 用例全绿

#### Scenario: 低核机器保底

- **WHEN** 非 CI 且可用 CPU 少于 4
- **THEN** `maxWorkers` 仍为 4
- **AND** 不因 worker 过少降低现有并发

#### Scenario: 参考机器耗时目标

- **WHEN** 在 16 核 WSL、11GB 内存的参考环境运行 `npm test`
- **THEN** 完整套件耗时 ≤180s
- **AND** 360 个测试全部通过

### Requirement: 废弃 hooks 清理与防回流

前端 `hooks/` 目录 MUST NOT 保留已被替代且无生产引用的旧版 hooks（`useCanvasRender`、`useContextMenu`、`useDrag`、`useFileState`、`useLoadingState`、`useSelection` 及废弃的 `logViewer.ts` 聚簇导出）；`hooks/index.ts` MUST NOT 再导出这些名称；生产源码 MUST NOT 引用这些旧 hook 名称。回归契约测试 SHALL 在任一文件回流或 barrel 恢复导出时失败。

#### Scenario: 废弃 hooks 文件不回流

- **WHEN** 运行 `legacyHooksGuard.test.ts`
- **THEN** `hooks/` 下不存在 `logViewer.ts`、`useCanvasRender.ts`、`useContextMenu.ts`、`useDrag.ts`、`useFileState.ts`、`useLoadingState.ts`、`useSelection.ts`
- **AND** 测试失败提示存在文件

#### Scenario: barrel 与生产代码不引用废弃 hooks

- **WHEN** 检查 `hooks/index.ts` 与所有生产 `.ts/.tsx` 源码
- **THEN** barrel 不包含这些旧 hook 的 `export * from` 导出
- **AND** 生产源码不出现 `useCanvasRender`、`useContextMenu`、`useDrag`、`useFileState`、`useLoadingState`、`useSelection` 引用

### Requirement: 废弃组件清理与防回流

前端源码 MUST NOT 保留已无生产引用的 legacy 组件 `components/InspectorPresets.tsx` 与 `components/common/ContextMenu.tsx`；生产 `.ts/.tsx` 源码 MUST NOT 从这两个模块路径导入。回归契约测试 SHALL 在任一文件回流或生产代码恢复导入时失败。

#### Scenario: 废弃组件文件不回流

- **WHEN** 运行 `legacyComponentGuard.test.ts`
- **THEN** `frontend/src/components/InspectorPresets.tsx` 与 `frontend/src/components/common/ContextMenu.tsx` 均不存在
- **AND** 任一文件存在时断言失败并列出路径

#### Scenario: 生产代码不导入废弃组件

- **WHEN** 扫描所有生产 `.ts/.tsx` 源码的 import 语句
- **THEN** 不存在从 `InspectorPresets` 或 `ContextMenu` 模块导入的路径

### Requirement: 废弃状态管理与查询解析工具清理

前端源码 MUST NOT 保留无引用的旧状态/工具模块：`contexts/FileContext.tsx`、`contexts/LayerContext.tsx`、`contexts/index.ts`、`utils/sqlParser.ts`；生产源码 MUST NOT 从这些模块路径导入 `FileContext`/`LayerContext`/`sqlParser`。回归契约测试 SHALL 在文件回流或生产导入恢复时失败。

#### Scenario: 旧 contexts 与 sqlParser 不回流

- **WHEN** 运行 `legacyComponentGuard.test.ts`
- **THEN** `frontend/src/contexts/` 与 `frontend/src/utils/sqlParser.ts` 均不存在
- **AND** 生产源码不出现上述模块导入路径

#### Scenario: 规则引擎等有规范依据的模块保留

- **WHEN** 执行清理
- **THEN** `rendering/ruleEngine.ts` 仍存在且其单测继续通过
- **AND** 不误删规范要求的通用规则引擎

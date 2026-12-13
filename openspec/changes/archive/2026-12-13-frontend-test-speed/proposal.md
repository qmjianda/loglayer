# Proposal

## Why

前端测试固定 `maxWorkers: 4`，在 16 核开发机上只用了 1/4 CPU：当前 67 文件 / 360 用例耗时约 249s。实测 8 workers 为 149s、12 workers 为 123s，均全绿；反馈时间还有明显下降空间。

## What Changes

- 抽出纯函数 `resolveMaxWorkers(isCI, cpuCount)`：
  - CI 固定 `4`，保持现有 runner 稳定性；
  - 本地 `min(12, max(4, availableParallelism()))`，高核机器用更多 worker，低核机器保底 4。
- `vite.config.ts` 使用 `node:os.availableParallelism()` 计算 worker 数。
- 新增 `frontend/src/test/workers.test.ts` 覆盖 CI、16 核、8 核、低核与非法输入。
- 不修改任何业务测试的断言或执行顺序。

## Capabilities

### New Capabilities

（无）

### Modified Capabilities

- `code-quality-gates`: 新增“前端测试反馈时间”要求（环境感知 worker 数）。

## Impact

- `vite.config.ts`
- 新增 `frontend/src/test/workers.ts`、`frontend/src/test/workers.test.ts`
- 不改变测试内容与 CI 并发策略

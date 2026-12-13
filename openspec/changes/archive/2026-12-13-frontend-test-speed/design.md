# Design

## Context

`vite.config.ts` 固定 `maxWorkers: 4`。当前开发机为 16 核 / 11GB WSL，测试耗时主要来自每个 jsdom worker 的环境与 import 时间（最近一次 4 workers：249s，environment 聚合 726s、import 聚合 139s），测试本体仅约 6s。

实测数据（同一套 67 文件 / 360 用例）：

| maxWorkers | 墙钟耗时 | 结果 |
|:----------:|---------:|:-----|
| 4 | 248.95s | 360 passed |
| 8 | 149.27s | 360 passed |
| 12 | 123.08s | 360 passed |

## Decisions

1. **本地按 CPU 提升并发，CI 固定 4**
   - GitHub Actions 常见 2 核，4 workers 已足够且保持现有稳定性；不在 CI 上放开到 12 避免超卖/超时。
   - 本地 `min(12, max(4, availableParallelism()))`：16 核用 12，8 核用 8，2 核仍用 4。
   - `availableParallelism()` 是 Node 18.14+ API，能感知 cgroup/容器 CPU 限制，比 `os.cpus().length` 更准确。

2. **纯函数 + 单测**
   - `frontend/src/test/workers.ts` 导出 `resolveMaxWorkers(isCI, cpuCount)`。
   - `vite.config.ts` 只做一次接线；测试直接覆盖分支，不依赖真实 CPU。
   - 避免在 config 文件里内联三元表达式导致不可测。

3. **不改测试隔离与项目拆分**
   - `isolate: false` 有跨文件污染风险；`vitest projects` 需要逐文件分类，收益不如并发直接。
   - 本次只调整并发，不改变测试内容与执行顺序。

## Test Strategy

- `frontend/src/test/workers.test.ts`：CI=4；16→12；8→8；2→4；0→4。
- 运行 `npm test` 实测参考机器耗时；目标 ≤180s 且 360 passed。
- `npx tsc --noEmit` 覆盖 helper 与 config 类型。

## Risks / Trade-offs

- **内存压力**：12 个 jsdom worker 在 11GB 环境实测通过；低内存机器会按 CPU 自动降到更低并发。
- **偶发超时**：高并发可能放大慢测试；本次实测 12 workers 全绿，若后续出现 flake 可下调上限。
- **CI 未提速**：CI 固定 4，保持稳定；本次目标是本地反馈时间。

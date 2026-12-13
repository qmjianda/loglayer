# Proposal

## Why

`docs/INDEXING_OPTIMIZATION.md` 仍把 23s 作为当前基线，并推荐未引入的 multiprocessing/numpy 方案；实际 `IndexingWorker.run` 是单线程 `re.finditer` + `array('Q')`，`docs/BENCHMARKS.md` 记录同 fixture 为 2.746s。`AGENTS.md` 对 e2e 是否复用既有服务前后矛盾（第 52 行说不会自动复用，第 110 行说会复用）。`LogRow` 注释仍称由 react-virtuoso 渲染，实际是 LogViewer 固定窗口。

## What Changes

- 重写 `docs/INDEXING_OPTIMIZATION.md`：当前实现、实测基线、已否决方案与原因、复现命令；不再提供未落地的代码示例。
- 修正 `AGENTS.md` 端口说明：默认重启服务，`--reuse`/`LOGLAYER_E2E_REUSE=1` 才复用。
- 修正 `LogRow` 虚拟化来源注释。
- 不新增依赖、不改运行时代码行为。

## Capabilities

### New Capabilities

- `documentation-accuracy`: 索引文档与 e2e 生命周期说明必须与代码/实测一致。

### Modified Capabilities

（无）

## Impact

- `docs/INDEXING_OPTIMIZATION.md`
- `AGENTS.md`
- `frontend/src/components/logViewer/LogRow.tsx`（仅注释）

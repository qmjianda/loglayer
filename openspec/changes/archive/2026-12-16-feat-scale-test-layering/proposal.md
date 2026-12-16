# Proposal

## Why

1.3GB 大文件 E2E 依赖高内存（峰值 2.4GB+），不能放进常规 PR CI；现有常规性能护栏只有 50k/100k 行小 fixture，无法尽早发现 100MB+ 规模下的耗时/内存回退。heavy e2e 也只靠本地手动跑，缺少定时/专用入口与清晰环境校验。

## What Changes

- 新增 `tests/benchmarks/benchmark_scale_guard.py`：确定性生成 128–200MB 规模日志，测量行索引、正则搜索、时间索引构建与查询耗时及峰值 RSS，输出 JSON 并按预算校验（超预算非 0）。常规 CI backend job 以 `--size-mb 128` 运行。
- 新增独立 `heavy-e2e.yml`（schedule + workflow_dispatch，不上 PR），先做内存预检、生成 1.3GB 日志后执行 `npm run e2e -- --heavy`；常规 light e2e 不受影响。
- 强化 e2e 环境自检：heavy 模式缺少大日志或可用内存 <6GB 直接 crit（退出码 2）并提示生成/内存要求。
- 更新 `tests/e2e/README.md` 记录分层命令、CI 规模护栏与 heavy 专用要求。
- 新增规模护栏单测/阈值测试与 workflow 契约测试。

## Capabilities

### New Capabilities

- `scale-performance-guard`: 中等规模（100–200MB）确定性性能/内存护栏。
- `heavy-e2e-layering`: 1.3GB heavy e2e 的独立定时/手动入口与 heavy 环境校验。

### Modified Capabilities

（无）

## Impact

- 测试：`tests/benchmarks/benchmark_scale_guard.py`、`tests/unit/test_benchmark_scale_guard.py`、`tests/unit/test_ci_runtime_matrix.py`
- CI：`.github/workflows/ci.yml`、新增 `.github/workflows/heavy-e2e.yml`
- 脚本/文档：`scripts/e2e.sh`、`scripts/e2e-env-check.sh`、`tests/e2e/README.md`

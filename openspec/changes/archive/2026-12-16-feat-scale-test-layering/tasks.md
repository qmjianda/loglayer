# Tasks

## 1. 验收测试（先红）

- [x] 1.1 `tests/unit/test_benchmark_scale_guard.py`：阈值评估失败消息、确定性小 fixture 生成与基准结果字段/计数。
- [x] 1.2 workflow 契约测试：CI 运行 `benchmark_scale_guard.py --size-mb 128`；`heavy-e2e.yml` 存在且仅 schedule/dispatch、生成大日志并运行 `npm run e2e -- --heavy`；env-check heavy 校验存在。
- [x] 1.3 运行目标 pytest 确认失败（红）。

## 2. 实现

- [x] 2.1 新增 scale guard 脚本（fixture/测量/JSON/阈值/峰值 RSS）。
- [x] 2.2 ci.yml backend job 增加 128MB scale guard step。
- [x] 2.3 新增 heavy-e2e.yml（内存预检、生成大日志、heavy e2e）。
- [x] 2.4 e2e.sh/env-check 支持 heavy 模式：缺少大日志或可用内存 <6GB 为 crit；README 更新分层说明。

## 3. 验证与收尾

- [x] 3.1 目标测试先红后绿；本地运行 `benchmark_scale_guard.py --size-mb 128` 记录结果与耗时
- [x] 3.2 全量 `python3 -m pytest -q` 连续两次、`ruff check backend tests tools`
- [x] 3.3 前端 `npx tsc --noEmit`、`npm run lint`、`npm run format:check`、`npm run build`、`npm test`（或确认无前端改动时至少 build/tsc）
- [x] 3.4 `openspec-cn validate` 并归档

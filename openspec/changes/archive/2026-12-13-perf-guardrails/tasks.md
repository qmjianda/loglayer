# Tasks

## 1. 护栏测试

- [x] 1.1 新增 `tests/unit/test_perf_guardrails.py`：`CountingHandle` + `BoundedInput(start=3,end=9)` 只读 `[3,9)`，输出切片正确。
- [x] 1.2 同文件：`CountingReader` + 共享缓存的时间索引，第二次查询不重建、只扫描候选块（≤1024 行），结果正确。
- [x] 1.3 运行护栏测试（3 passed / 0.42s；属于回归护栏，首次即绿）。

## 2. CI 接入

- [x] 2.1 `ci.yml` 后端 job 在完整 pytest 前增加快速 guard step。
- [x] 2.2 确认 guard 耗时 <5s（0.42s）。

## 3. 验证

- [x] 3.1 `python3 -m pytest tests/unit/test_perf_guardrails.py -q`（3 passed）
- [x] 3.2 `python3 -m pytest -q` 全绿（309 passed / 40.17s）
- [x] 3.3 `ruff check backend tests` 通过
- [x] 3.4 人工检查 CI YAML（PyYAML 解析通过）

## 4. 收尾

- [x] 4.1 `openspec-cn validate perf-guardrails --strict`
- [x] 4.2 归档变更

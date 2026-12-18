# Tasks

## 1. 验收测试（先红）

- [x] 1.1 sync_decorations 单次同步退役旧 stats worker。
- [x] 1.2 连续多次同步不残留未取消的旧 worker。
- [x] 1.3 目标测试确认先红。

## 2. 实现

- [x] 2.1 sync_decorations 提交状态后退役旧 stats worker。
- [x] 2.2 _start_pipeline 退役 worker 时从 workers 字典 pop。

## 3. 验证

- [x] 3.1 目标 pytest、全量 pytest、ruff 通过。
- [x] 3.2 tsc、lint、format:check、build 通过。
- [x] 3.3 相关 e2e/集成测试通过。
- [x] 3.4 `openspec-cn validate fix-stats-worker-lifecycle --strict` 通过并归档。

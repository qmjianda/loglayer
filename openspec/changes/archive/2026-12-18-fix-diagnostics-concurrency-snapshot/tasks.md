# Tasks

## 1. 验收测试（先红）

- [x] 1.1 遍历 `_sessions` 期间删除另一会话不抛异常且返回快照（修复前红）。
- [x] 1.2 `search_matches` 二次读取被置空不抛 TypeError（修复前红）。

## 2. 实现

- [x] 2.1 `get_diagnostics` 快照会话表、锁内单次读取属性并复制 timing 字典。

## 3. 验证

- [x] 3.1 目标 pytest、全量 pytest、ruff 通过。
- [x] 3.2 tsc、lint、format:check、build 通过。
- [x] 3.3 相关 e2e 通过。
- [x] 3.4 `openspec-cn validate fix-diagnostics-concurrency-snapshot --strict` 通过并归档。

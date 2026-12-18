# Tasks

## 1. 验收测试（先红）

- [x] 1.1 新增 AST 契约测试扫描后端 print 前缀（当前 13 处失败 → 红）。

## 2. 实现

- [x] 2.1 为 file_bridge/signal/utils/workers/highlight/rowtint 日志补 `[Module]` 前缀，统一 timing 前缀构造。

## 3. 验证

- [x] 3.1 目标 pytest、全量 pytest、ruff 通过。
- [x] 3.2 tsc、lint、format:check、build 通过。
- [x] 3.3 相关 e2e 通过。
- [x] 3.4 `openspec-cn validate fix-backend-log-module-prefix --strict` 通过并归档。

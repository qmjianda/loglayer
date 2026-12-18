# Tasks

## 1. 验收测试（先红）

- [x] 1.1 连续 F2 与 Shift+F2 乱序返回仅应用最新结果（修复前旧响应覆盖 → 红）。

## 2. 实现

- [x] 2.1 增加 navSeqRef 请求序号校验。

## 3. 验证

- [x] 3.1 目标 vitest、changed-line coverage 通过。
- [x] 3.2 tsc、lint、format:check、build、全量 pytest/ruff 通过。
- [x] 3.3 全量 vitest、相关 e2e 通过。
- [x] 3.4 `openspec-cn validate fix-bookmark-nav-response-order --strict` 通过并归档。

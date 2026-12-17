# Tasks

## 1. 验收测试（先红）

- [x] 1.1 设计系统 CSS 契约测试断言全局 pointer/not-allowed 规则。
- [x] 1.2 e2e 断言侧栏可点击按钮计算 cursor 为 pointer（修复前 default → 红）。
- [x] 1.3 目标测试确认先红。

## 2. 实现

- [x] 2.1 index.css 增加全局按钮/role=button 光标基础规则。

## 3. 验证

- [x] 3.1 目标 vitest/e2e、changed-line coverage 通过。
- [x] 3.2 tsc、lint、format:check、build、全量 pytest/ruff 通过。
- [x] 3.3 全量 vitest 通过。
- [x] 3.4 `openspec-cn validate fix-clickable-cursor-pointer --strict` 通过并归档。

# Tasks

## 1. 验收测试（先红）

- [x] 1.1 源码契约测试发现 legacy `MainLayout.tsx`/`Show Sidebar` 失败（修复前红）。

## 2. 实现

- [x] 2.1 删除未引用 `frontend/src/components/layouts/MainLayout.tsx`。

## 3. 验证

- [x] 3.1 目标 vitest、全量 vitest、全量 pytest、ruff 通过。
- [x] 3.2 tsc、lint、format:check、build 通过。
- [x] 3.3 相关 e2e 通过。
- [x] 3.4 `openspec-cn validate fix-mainlayout-dead-code --strict` 通过并归档。

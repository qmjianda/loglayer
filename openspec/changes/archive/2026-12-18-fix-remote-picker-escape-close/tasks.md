# Tasks

## 1. 验收测试（先红）

- [x] 1.1 Esc 关闭选择器且不冒泡全局监听（修复前失败 → 红）。
- [x] 1.2 容器具备模态对话框语义与可访问名称（修复前失败 → 红）。

## 2. 实现

- [x] 2.1 捕获阶段处理 Escape 关闭；容器补 dialog/aria 属性。

## 3. 验证

- [x] 3.1 目标 vitest、changed-line coverage 通过。
- [x] 3.2 tsc、lint、format:check、build、全量 pytest/ruff 通过。
- [x] 3.3 全量 vitest、相关 e2e 通过。
- [x] 3.4 `openspec-cn validate fix-remote-picker-escape-close --strict` 通过并归档。

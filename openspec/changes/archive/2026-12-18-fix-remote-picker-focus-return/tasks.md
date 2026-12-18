# Tasks

## 1. 验收测试（先红）

- [x] 1.1 关闭选择器后焦点返回原触发元素（修复前 activeElement=body → 红）。
- [x] 1.2 再次打开后卸载同样恢复焦点。

## 2. 实现

- [x] 2.1 渲染阶段捕获触发元素引用，关闭/卸载 cleanup 恢复焦点。

## 3. 验证

- [x] 3.1 目标 vitest、changed-line coverage 通过。
- [x] 3.2 tsc、lint、format:check、build、全量 pytest/ruff 通过。
- [x] 3.3 全量 vitest、相关 e2e 通过。
- [x] 3.4 `openspec-cn validate fix-remote-picker-focus-return --strict` 通过并归档。

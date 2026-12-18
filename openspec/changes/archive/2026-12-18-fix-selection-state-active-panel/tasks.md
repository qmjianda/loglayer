# Tasks

## 1. 验收测试（先红）

- [x] 1.1 面板失活清空选中文本并移除全局监听（修复前保留监听/不清空 → 红）。
- [x] 1.2 激活面板卸载清空选中文本状态（修复前未调用 → 红）。

## 2. 实现

- [x] 2.1 选择监听仅绑定激活面板；失活/卸载清空；非激活面板卸载不干扰。

## 3. 验证

- [x] 3.1 目标 vitest、changed-line coverage 通过。
- [x] 3.2 tsc、lint、format:check、build、全量 pytest/ruff 通过。
- [x] 3.3 全量 vitest、相关 e2e 通过。
- [x] 3.4 `openspec-cn validate fix-selection-state-active-panel --strict` 通过并归档。

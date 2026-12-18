# Tasks

## 1. 验收测试（先红）

- [x] 1.1 跳转后卸载清理未触发定时器（修复前 timer count=1 → 红）。
- [x] 1.2 150ms 后正常清除滚动信号。

## 2. 实现

- [x] 2.1 useUIState 增加卸载定时器 cleanup。

## 3. 验证

- [x] 3.1 目标 vitest、changed-line coverage 通过。
- [x] 3.2 tsc、lint、format:check、build、全量 pytest/ruff 通过。
- [x] 3.3 全量 vitest、相关 e2e 通过。
- [x] 3.4 `openspec-cn validate fix-jump-timer-unmount-cleanup --strict` 通过并归档。

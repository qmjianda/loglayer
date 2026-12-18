# Tasks

## 1. 验收测试（先红）

- [x] 1.1 `useDebouncedValue.test.ts`：resetKey 变化立即采用新值、同 key 继续防抖（修复前失败）。
- [x] 1.2 `useSearch.test.ts`：切换面板后 rank/index 保持且同步使用目标面板查询（修复前 rank 变 -1 失败）。

## 2. 实现

- [x] 2.1 `useDebouncedValue` 增加可选 resetKey 即时切换逻辑。
- [x] 2.2 `useSearch` 以 activePanelId 作为 resetKey。

## 3. 验证

- [x] 3.1 目标测试、全量 vitest、全量 pytest、ruff 通过。
- [x] 3.2 tsc、lint、format:check、build 通过。
- [x] 3.3 相关 e2e 通过。
- [x] 3.4 `openspec-cn validate fix-search-panel-switch-debounce --strict` 通过并归档。

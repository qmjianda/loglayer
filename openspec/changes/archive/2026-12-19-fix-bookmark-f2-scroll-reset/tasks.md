# Tasks

## 1. 验收测试（先红）

- [x] 1.1 `useBookmarkLogic.test.ts` 使用真实 `useState` 组合，F2 导航后高亮更新，断言 150ms 后 `scrollToIndex` 为 null（修复前 600ms 仍为 5 失败）。

## 2. 实现

- [x] 2.1 拆分滚动定时器卸载 cleanup 与 F2 监听 cleanup。

## 3. 验证

- [x] 3.1 目标测试、全量 vitest、全量 pytest、ruff 通过。
- [x] 3.2 tsc、lint、format:check、build 通过。
- [x] 3.3 相关 e2e 通过。
- [x] 3.4 `openspec-cn validate fix-bookmark-f2-scroll-reset --strict` 通过并归档。

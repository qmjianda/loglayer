# Design

## Context

`useSearchHistory` 只在挂载加载与 `addToHistory` 时读取设置上限；设置变化不触发 history state 改变，因此旧列表保留。

## Decisions

- 渲染期读取 `historyLimit = getHistoryLimit()`（一次小 localStorage 解析），新增 `useEffect([historyLimit])`：`prev.length <= limit` 直接返回原 state；超限则 `prev.slice(0, limit)` + `persistHistory`。
- 保留加载 effect 的规范化/迁移写回与 `addToHistory` 实时读取上限逻辑；不引入全局设置事件总线。
- 测试通过 `rerender()` 触发重新读取上限（App 中设置变化会因 SettingsProvider 重渲染整棵树）。

## Risks

- 低风险：仅在超限时截断并写回；未超限不产生额外写入。

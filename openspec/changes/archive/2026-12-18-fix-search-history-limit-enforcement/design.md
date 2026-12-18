# Design

## Context

`limitRef = useRef(getHistoryLimit())` 只在挂载时初始化，并由 `useEffect([searchHistory])` 更新；设置变化不会触发 `searchHistory` 变化，因此新增历史使用旧上限。加载 effect 直接 `setSearchHistory(items)` 未应用上限。

## Decisions

- 加载：`items.slice(0, getHistoryLimit())` 后写入 state 与 storage，保证展示与持久化都不超过设置上限；脏数据规范化和旧格式迁移逻辑保持。
- 新增：去掉 `limitRef` 及同步 effect，在 `addToHistory` 内实时读取 `getHistoryLimit()`，成本为一次 localStorage 解析（用户回车触发，非热路径）。
- 不引入设置变更事件系统；目的仅为上限在执行点（加载/新增）真实生效。

## Risks

- 低风险：仅截断策略与首次新增上限修正；正常上限 50 行为不变。

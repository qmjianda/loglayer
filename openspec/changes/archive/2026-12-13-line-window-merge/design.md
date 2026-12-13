# Design

## Context

`LogViewer.tsx` 两段 effect 各自实现：

```ts
const next = new Map(prev);
lines.forEach((line, idx) => { if (line == null) return; next.set(start + idx, line); });
if (next.size > MAX_CACHED_LINES) {
  const center = Math.floor((start + end) / 2);
  for (const key of next.keys()) {
    if (Math.abs(Number(key) - center) > CACHE_CLEAR_DISTANCE) next.delete(key);
  }
}
```

主预取还内联 `lines.length === expected && !hasNull` 判定。

## Decisions

1. **纯函数放在 `utils/lineWindow.ts`**
   - `mergeLineWindow` 只负责合并，便于单测；
   - `applyLineWindow` 组合合并 + 裁剪；
   - `isCompleteLineWindow` 统一完整性判定。
   - 参数显式传入上限/距离，避免 utils 反向依赖 `LOG_VIEWER` 常量。

2. **LogViewer 只做接线**
   - 主预取：`ok = isCompleteLineWindow(lines, expected)`；`setBridgedLines(prev => applyLineWindow(...))`。
   - 缺口补拉：同一 `applyLineWindow`，不再复制 Map/裁剪代码。
   - 调试日志中的 null 跳过数量在主预取里用一次 `lines.filter` 计算，仅 `_isDebug` 时执行。

3. **不抽 hook（本步范围）**
   - `useProcessedLineWindow` 会同时收拢 fetch/版本/ref，改动面大；先用纯函数消除重复，后续如需再抽 hook。

## Test Strategy

- `lineWindow.test.ts`：
  - null 跳过 + `start` 偏移；
  - 保留已有键；
  - 超上限按中心裁剪；未超上限不裁剪；
  - 完整/短包/含 null 判定。
- `npm test`、`tsc`/`lint`/`format`、e2e `test_prefetch_holes` 与 58 例回归。

## Risks / Trade-offs

- **Map 迭代删除**：在 `for (const key of next.keys())` 中 delete 当前键在 JS 中是安全的；保持原行为。
- **中心计算**：使用 `Math.floor((start + end) / 2)`，与现有实现一致。
- **调试日志**：仅在 `_isDebug` 时额外过滤一次，热路径无开销。

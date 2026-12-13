# Proposal

## Why

`LogViewer` 的主预取与缺口对账各写了一份“合并行数据 + 超上限按中心裁剪”的逻辑，`ok` 完整性判定也内联在主预取里。两处容易分叉，且合并/裁剪缺少独立测试。

## What Changes

- 新增 `frontend/src/utils/lineWindow.ts` 纯函数：
  - `mergeLineWindow(prev, lines, start)`：跳过 null，按 `start + idx` 写入新 Map；
  - `applyLineWindow(prev, lines, start, center, maxCached, clearDistance)`：合并 + 超上限按中心裁剪；
  - `isCompleteLineWindow(lines, expected)`：长度匹配且无 null。
- `LogViewer` 主预取与缺口补拉统一调用这些函数，删除重复的 Map/裁剪代码。
- 新增 `frontend/src/utils/lineWindow.test.ts` 覆盖 null、偏移、裁剪、短包。

## Capabilities

### New Capabilities

（无）

### Modified Capabilities

- `log-viewer-lazy-loading`: 新增“行窗口合并与裁剪统一”的行为要求。

## Impact

- 新增 `frontend/src/utils/lineWindow.ts`、`lineWindow.test.ts`
- `frontend/src/components/LogViewer.tsx`
- 不改变拉取时机、缓存上限或 e2e 交互

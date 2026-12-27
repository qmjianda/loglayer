# Proposal

## Why

宿主 `statsFinished` 每次推送的是当前视图/搜索/装饰层的完整统计快照，但前端 `App.tsx` 的 `onStatsFinished` 将新快照与旧 `layerStats` 合并（`{ ...prev, ...stats }`）：

- 删除/禁用查询图层或清空搜索后，旧图层的 `distribution` 仍残留在 `processedCache[fileId].layerStats`；
- `Overview Ruler` 直接遍历 `Object.entries(layerStats)`，导致已移除图层/已清空搜索的高亮分布继续显示，且图层徽章缓存可能读到过期计数。

先红：抽出的 `utils/layerStats.ts::applyStatsFinished` 先沿用旧合并语义，`layerStats.test.ts` 断言替换语义失败（`search` 残留）。

## What Changes

- 新增 `frontend/src/utils/layerStats.ts::applyStatsFinished`：保留文件其它缓存字段（`searchMatchCount` 等），仅将 `layerStats` 整体替换为最新快照（浅拷贝避免共享引用）。
- `App.tsx` 的 `onStatsFinished` 调用该工具函数。
- 新增 `frontend/src/utils/layerStats.test.ts` 覆盖已移除图层/搜索清理、保留其它文件与默认搜索计数、浅拷贝隔离。

## Capabilities

### Modified Capabilities

- `layer-interaction`：前端统计更新以宿主完整快照替换 `layerStats`，不再残留已移除图层/搜索分布。

## Impact

- 前端：`frontend/src/App.tsx`、`frontend/src/utils/layerStats.ts`、`frontend/src/utils/layerStats.test.ts`
- Rust/协议无变化、不改版本号。

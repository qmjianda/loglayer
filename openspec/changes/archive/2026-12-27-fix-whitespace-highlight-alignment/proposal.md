# Proposal

## Why

`LogRow` 在 `showWhitespace` 开启时把 `\t` 展开为 `→ `（1 个 UTF-16 单元变 2 个），但高亮段（搜索 `HIGHLIGHT` 与引擎/图层 `segments`）仍按原始 `content` 的 UTF-16 偏移计算：

- `mergeHighlights` 以 `displayContent.length` 作为内容长度，却用原始坐标的段区间；
- 渲染时对 `displayContent.substring(seg.start, seg.end)` 切片。

结果：行内任意 tab 之后的搜索/图层高亮整体右移（每个 tab 偏 1 个字符），高亮文字被截断或错位；多条 tab 时偏移累加。违反 `log-viewer-rendering`「高亮与装饰」中“高亮背景精确覆盖匹配文字，无偏移”的要求。

先红：新增 `LogRow.test.tsx` 两个用例：
- 搜索 `ERROR` 于 `a\tb ERROR`，`<mark>` 实际文本 `·ERRO`（期望 `ERROR`）；
- 引擎段覆盖 `\tX\tbold` 的 `bold`，高亮 span 实际为 `→ bo`（期望 `bold`）。

## What Changes

- `LogRow.tsx`：高亮段先在原始 `content` 坐标下经 `mergeHighlights` 合并；仅当 `showWhitespace` 开启时，通过 `mapSegmentsToDisplay` 把段起止偏移映射到 tab 展开后的显示坐标（逐段 O(n) 单遍扫描，无 tab 时直接返回原数组，不分配映射表）。
- 保持无 tab / 关闭 `showWhitespace` 时的原有坐标与行为不变；不改变高亮匹配计算与渲染器接口。
- 新增 `LogRow.test.tsx` 回归测试（搜索高亮 + 引擎渲染段两类）。

## Capabilities

### Modified Capabilities

- `log-viewer-rendering`：开启空白字符显示时，tab 展开后的高亮段仍必须与显示文本精确对齐。

## Impact

- 前端：`frontend/src/components/logViewer/LogRow.tsx`、新增 `LogRow.test.tsx`
- 协议/后端无变化、不改版本号。

# Proposal

## Why

`LogRow.tsx::mergeHighlights` 声称将可能重叠的高亮段合并为不重叠段，但当前实现按 `(start, end)` 排序后直接切片 `substring(seg.start, seg.end)`：

- 部分重叠（如 `[0,4)` 与 `[2,6)`）会依次输出 `abcdef` 中 `[0,4)` 与 `[2,6)`，导致重叠字符被渲染两次（实测 `abcdcdef`，丢失/重复可见文本）；
- 同起点不同终点（如搜索 `ERR` `[0,3)` 与 LEVEL `ERROR` `[0,5)`）排序把短段放前，随后长段再次从头切片，出现 `ERRERROR` 重复；
- 被较长段包含的后段（搜索 `RR` 位于 LEVEL `ERROR` 内）被判为 `end <= cursor` 直接丢弃，搜索高亮不可见；同区间重叠时先出现的段获胜，与“后段优先”的绘制顺序相反。

违反 `log-viewer-rendering`「高亮与装饰」：“高亮背景精确覆盖匹配文字，无偏移”，且用户可见文本被重复。先红：`LogRow.test.tsx` 新增 3 个用例，分别得到 `ERROR` 重复（`ERRERROR failure`）、`abcdcdef`、同区间保留前段红色（期望后段蓝色）。

## What Changes

- `LogRow.tsx::mergeHighlights` 重写为端点扫描 + 按输入顺序优先级的大顶堆（O(k log k)）：
  - 将段裁剪到 `[0, contentLength)` 后收集所有端点并排序去重；
  - 每个基本区间 `[x, nextX)` 选取覆盖它的优先级最高（输入顺序最靠后）的高亮样式，否则 plain；
  - 相邻同一样式合并，输出严格连续、不重叠且覆盖全部内容一次。
- 输入顺序保持 `[...layerHighlights, ...searchSegments]`：搜索高亮优先于图层段；图层段按渲染器顺序后段覆盖前段。
- 普通行（单段/无重叠）结果与旧实现一致；不改变后端 `style_token` 协议与渲染器。

## Capabilities

### Modified Capabilities

- `log-viewer-rendering`：重叠高亮必须输出非重叠连续段，字符不重复/遗漏，后段（搜索优先）覆盖前段样式。

## Impact

- 前端：`frontend/src/components/logViewer/LogRow.tsx`、`LogRow.test.tsx`
- 协议/后端无变化、不改版本号。

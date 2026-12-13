# Design

## Context

`LogViewer` 的几何计算是纯数学：`realTotalHeight = totalLines * lineHeight`，超过 30M px 时压缩物理高度并按比例映射滚动；渲染窗口由可见行数与固定 50 行缓冲推导。滚动位置存储在模块级 Map，浮层是三个 `createPortal`。

## Decisions

1. **滚动记忆 `utils/scrollMemory.ts`**
   - `Map<string, number>`，插入序即 LRU；上限 256。
   - `rememberScrollPosition` 重复 key 先删后插；`readScrollPosition` 返回值。
   - 纯模块，便于单测；不再由 LogViewer 持有 Map。

2. **几何纯函数 `utils/viewerGeometry.ts`**
   - `computeScrollGeometry(totalLines, lineHeight, viewportHeight, scrollTop, scrollMargin)` 返回总高、是否缩放、物理/逻辑最大滚动、逻辑 scrollTop。
   - `computeRenderWindow(totalLines, lineHeight, viewportHeight, logicalScrollTop)` 返回 `topVisibleLine/visibleRows/windowBuffer/windowSize/maxWindowStart/desiredWindowStart`。
   - 常量 `MAX_SCROLL_HEIGHT = 30_000_000` 与窗口缓冲下限 50 集中于此。

3. **`useViewerGeometry`**
   - 入参：`totalLines/lineHeight/scrollKey`。
   - 拥有 `containerRef`、`scrollTop`、`viewportHeight` 状态与测量 effect（ResizeObserver + resize + rAF/timeout 兜底）。
   - 原生 scroll 监听写 `scrollMemory` 并同步 state；超大文件 wheel 按逻辑行滚动。
   - 窗口 `windowStart` 的滑动条件保持原逻辑（越界/向上/可见区超出/半缓冲漂移）。
   - 返回 `measureViewport`、`setScrollTop`、`setWindowStart` 供 watch/fileId effect 使用。

4. **`LogViewerOverlays`**
   - 接收菜单/评论/JSON 状态与关闭回调，内部保留复制、过滤、高亮、书签、JSON 展开逻辑。
   - 仍使用 `createPortal(..., document.body)`，定位与键盘导航行为不变。

## Test Strategy

- `scrollMemory.test.ts`：读写、LRU 淘汰、重复 key 刷新。
- `viewerGeometry.test.ts`：0 行、普通文件、30M 缩放、窗口边界（顶部/底部）。
- `LogViewerOverlays.test.tsx`：菜单项渲染、复制整行回调、JSON 展开。
- 现有 `LogViewer.scrollPerf/empty/contextMenu/staleFetch`、`npm test`、`split_preserve_scroll` e2e 回归。

## Risks / Trade-offs

- 几何 hook 涉及原生监听与 rAF，行为必须逐行保持；分阶段替换并跑现有滚动测试。
- 浮层组件 props 较多，但把 portal 与业务分支从主组件移出，主组件更接近“编排层”。

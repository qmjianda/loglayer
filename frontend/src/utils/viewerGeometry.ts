/** LogViewer 缩放几何与渲染窗口的纯计算。 */

// 浏览器滚动容器安全高度上限（Chrome ~33.5M px），留余量
export const MAX_SCROLL_HEIGHT = 30_000_000;

// 窗口缓冲下限：首屏挂载时可见行少，固定下限避免小文件一次渲染过多行
const MIN_WINDOW_BUFFER = 50;

export interface ScrollGeometry {
  realTotalHeight: number;
  virtualTotalHeight: number;
  useScaling: boolean;
  maxPhysicalScroll: number;
  maxLogicalScroll: number;
  logicalScrollTop: number;
}

/** 物理 scrollTop → 逻辑 scrollTop（超大文件按比例映射）。 */
export function computeScrollGeometry(
  totalLines: number,
  lineHeight: number,
  viewportHeight: number,
  scrollTop: number,
  scrollMargin: number,
): ScrollGeometry {
  const realTotalHeight = totalLines * lineHeight;
  const useScaling = realTotalHeight > MAX_SCROLL_HEIGHT;
  // spacer 高度：缩放时用上限，非缩放时至少覆盖视口（避免短文件出现假滚动条）
  const scaledHeight = useScaling ? MAX_SCROLL_HEIGHT : realTotalHeight;
  const virtualTotalHeight =
    Math.max(viewportHeight, scaledHeight) + (scaledHeight > viewportHeight ? scrollMargin : 0);

  const maxPhysicalScroll = Math.max(0, virtualTotalHeight - viewportHeight);
  const maxLogicalScroll = Math.max(0, realTotalHeight - viewportHeight);
  const logicalScrollTop =
    useScaling && maxPhysicalScroll > 0
      ? (scrollTop / maxPhysicalScroll) * maxLogicalScroll
      : scrollTop;

  return {
    realTotalHeight,
    virtualTotalHeight,
    useScaling,
    maxPhysicalScroll,
    maxLogicalScroll,
    logicalScrollTop,
  };
}

export interface RenderWindow {
  topVisibleLine: number;
  visibleRows: number;
  windowBuffer: number;
  windowSize: number;
  maxWindowStart: number;
  desiredWindowStart: number;
}

/** 固定大小渲染窗口：随 topVisibleLine 平移，缓冲取可见行与 50 的较大者。 */
export function computeRenderWindow(
  totalLines: number,
  lineHeight: number,
  viewportHeight: number,
  logicalScrollTop: number,
): RenderWindow {
  const topVisibleLine = Math.max(0, Math.floor(logicalScrollTop / lineHeight));
  const visibleRows = Math.max(1, Math.ceil(viewportHeight / lineHeight));
  const windowBuffer = Math.max(MIN_WINDOW_BUFFER, visibleRows);
  const windowSize = Math.min(totalLines, visibleRows + 2 * windowBuffer);
  const maxWindowStart = Math.max(0, totalLines - windowSize);
  const desiredWindowStart = Math.max(0, Math.min(topVisibleLine - windowBuffer, maxWindowStart));

  return {
    topVisibleLine,
    visibleRows,
    windowBuffer,
    windowSize,
    maxWindowStart,
    desiredWindowStart,
  };
}

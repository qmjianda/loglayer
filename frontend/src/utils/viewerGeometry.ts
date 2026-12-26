/** LogViewer 缩放几何与渲染窗口的纯计算。 */

// 浏览器滚动容器安全高度上限（Chrome ~33.5M px），留余量
export const MAX_SCROLL_HEIGHT = 30_000_000;

/** 可滚动文件底部显式留白占视口高度的比例（同时吸收缩放舍入误差，提升观感） */
export const BOTTOM_BLANK_RATIO = 0.5;

// 窗口缓冲下限：首屏挂载时可见行少，固定下限避免小文件一次渲染过多行
const MIN_WINDOW_BUFFER = 50;

export interface ScrollGeometry {
  realTotalHeight: number;
  logicalTotalHeight: number;
  virtualTotalHeight: number;
  bottomBlank: number;
  useScaling: boolean;
  /** 物理 scrollTop 的最大值（夹取后） */
  scrollTop: number;
  maxPhysicalScroll: number;
  maxLogicalScroll: number;
  logicalScrollTop: number;
}

/** 物理 scrollTop → 逻辑 scrollTop（超大文件按比例映射，含显式底部留白）。 */
export function computeScrollGeometry(
  totalLines: number,
  lineHeight: number,
  viewportHeight: number,
  scrollTop: number,
): ScrollGeometry {
  const realTotalHeight = Math.max(0, totalLines * lineHeight);
  const scrollable = realTotalHeight > viewportHeight;
  const bottomBlank = scrollable ? Math.round(viewportHeight * BOTTOM_BLANK_RATIO) : 0;
  const logicalTotalHeight = realTotalHeight + bottomBlank;
  const useScaling = realTotalHeight > MAX_SCROLL_HEIGHT;

  const physicalContentHeight = useScaling ? MAX_SCROLL_HEIGHT : realTotalHeight;
  const physicalBottomBlank =
    useScaling && realTotalHeight > 0
      ? bottomBlank * (MAX_SCROLL_HEIGHT / realTotalHeight)
      : bottomBlank;
  const virtualTotalHeight = Math.max(
    viewportHeight,
    Math.ceil(physicalContentHeight + physicalBottomBlank),
  );
  const maxPhysicalScroll = Math.max(0, virtualTotalHeight - viewportHeight);
  const maxLogicalScroll = Math.max(0, logicalTotalHeight - viewportHeight);
  const clampedScrollTop = Math.min(Math.max(scrollTop, 0), maxPhysicalScroll);
  const logicalScrollTop =
    useScaling && maxPhysicalScroll > 0
      ? (clampedScrollTop / maxPhysicalScroll) * maxLogicalScroll
      : clampedScrollTop;

  return {
    realTotalHeight,
    logicalTotalHeight,
    virtualTotalHeight,
    bottomBlank,
    useScaling,
    scrollTop: clampedScrollTop,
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

export interface RulerGeometry {
  thumbHeight: number;
  thumbTop: number;
}

/** Overview Ruler 视口指示条几何：按物理滚动比例在 track 内移动。 */
export function computeRulerGeometry(
  scrollTop: number,
  maxPhysicalScroll: number,
  viewportHeight: number,
  realTotalHeight: number,
): RulerGeometry {
  if (viewportHeight <= 0 || realTotalHeight <= 0) {
    return { thumbHeight: 0, thumbTop: 0 };
  }
  const ratio = viewportHeight / realTotalHeight;
  const thumbHeight = Math.min(viewportHeight, Math.max(5, ratio * viewportHeight));
  const trackRange = Math.max(0, viewportHeight - thumbHeight);
  if (trackRange <= 0 || maxPhysicalScroll <= 0) {
    return { thumbHeight, thumbTop: 0 };
  }
  const fraction = Math.max(0, Math.min(1, scrollTop / maxPhysicalScroll));
  return { thumbHeight, thumbTop: fraction * trackRange };
}

/** ruler 指针 y 坐标 → 滚动容器物理 scrollTop（指示条中心跟随指针，覆盖全量范围）。 */
export function rulerPointerYToScrollTop(
  pointerY: number,
  viewportHeight: number,
  thumbHeight: number,
  maxPhysicalScroll: number,
): number {
  if (viewportHeight <= 0 || maxPhysicalScroll <= 0) return 0;
  const trackRange = Math.max(0, viewportHeight - thumbHeight);
  if (trackRange <= 0) return 0;
  const clampedY = Math.max(0, Math.min(viewportHeight, pointerY));
  const thumbTop = Math.max(0, Math.min(trackRange, clampedY - thumbHeight / 2));
  return (thumbTop / trackRange) * maxPhysicalScroll;
}

/** 自绘滚动条的滑块几何（参考 VS Code ScrollbarState / OverlayScrollbars 最小滑块策略）。 */

/** 滑块沿轨道方向的最小可抓取长度（44px 对齐增强目标尺寸，便于鼠标拖动） */
export const MIN_SCROLLBAR_THUMB_SIZE = 44;

export interface ScrollbarMetrics {
  needed: boolean;
  thumbSize: number;
  thumbPosition: number;
  trackTravel: number;
  maxScroll: number;
  /** 物理滚动量 → 滑块位移（px / px） */
  scrollRatio: number;
}

export interface ScrollbarGeometryInput {
  trackSize: number;
  visibleSize: number;
  scrollSize: number;
  scrollPosition: number;
  minThumbSize?: number;
}

export function computeScrollbarThumb({
  trackSize,
  visibleSize,
  scrollSize,
  scrollPosition,
  minThumbSize = MIN_SCROLLBAR_THUMB_SIZE,
}: ScrollbarGeometryInput): ScrollbarMetrics {
  const safeTrack = Math.max(0, trackSize);
  const maxScroll = Math.max(0, scrollSize - visibleSize);
  const needed = safeTrack > 0 && visibleSize > 0 && scrollSize > visibleSize;

  if (!needed) {
    return {
      needed: false,
      thumbSize: 0,
      thumbPosition: 0,
      trackTravel: 0,
      maxScroll,
      scrollRatio: 0,
    };
  }

  const proportional = Math.round((safeTrack * visibleSize) / scrollSize);
  const thumbSize = Math.min(safeTrack, Math.max(minThumbSize, proportional));
  const trackTravel = Math.max(0, safeTrack - thumbSize);
  const scrollRatio = maxScroll > 0 ? trackTravel / maxScroll : 0;
  const clampedPosition = Math.min(Math.max(scrollPosition, 0), maxScroll);
  const thumbPosition =
    scrollRatio > 0
      ? Math.min(trackTravel, Math.max(0, Math.round(clampedPosition * scrollRatio)))
      : 0;

  return {
    needed: true,
    thumbSize,
    thumbPosition,
    trackTravel,
    maxScroll,
    scrollRatio,
  };
}

/** 把滑块顶部位置（px）换算回滚动位置（用于轨道点击）。 */
export function scrollTopForThumbTop(thumbTop: number, metrics: ScrollbarMetrics): number {
  if (!metrics.needed || metrics.scrollRatio <= 0) return 0;
  const clampedTop = Math.min(Math.max(thumbTop, 0), metrics.trackTravel);
  return Math.min(metrics.maxScroll, Math.max(0, clampedTop / metrics.scrollRatio));
}

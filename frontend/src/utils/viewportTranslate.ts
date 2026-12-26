/**
 * 日志视图内容窗口的逻辑偏移。
 *
 * 内容窗口拆为两层：父层随物理 scrollTop 平移并裁剪到视口高度；内层行容器
 * 只承担逻辑窗口偏移 `windowStart*lineHeight - logicalScrollTop`。
 * 稳定后行屏幕位置 = windowStart*lineHeight - logicalScrollTop（连续，不按行跳动）。
 *
 * @param windowStart      渲染窗口首行逻辑行号
 * @param lineHeight       行高（px）
 * @param logicalScrollTop 逻辑滚动位置（px；非缩放时等于物理 scrollTop）
 */
export function computeViewportTranslateY(
  windowStart: number,
  lineHeight: number,
  logicalScrollTop: number,
): number {
  return windowStart * lineHeight - logicalScrollTop;
}
